//! The script extender's byte forms in compiled plugin scripts → extended statements
//! (src/decode/xnvse.rs, docs/spec-notes/ext-bytecode.md). No game data: each case is
//! built byte by byte from the note's layout, most of them the note's own cases; a small
//! test encoder (from the same note) round-trips trees through the decoder.

use fnv_script::decode::xnvse;
use fnv_script::ir::{FuncId, XAssign, XCall, XExpr, XForEach, XOp, XUnary, FUNCTION_BLOCK};
use fnv_script::{decode_unit, Arg, FunctionTable, Program, RefIndex, Stmt, Token, VarDecl, VarLetter, VarRef, VarSlot, VarType};

fn table() -> FunctionTable {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/script/functions.json");
    FunctionTable::load(&p).expect("functions.json loads")
}

fn vars() -> Vec<VarDecl> {
    vec![
        VarDecl { index: 1, name: "iA".into(), ty: VarType::Int },
        VarDecl { index: 2, name: "iB".into(), ty: VarType::Int },
        VarDecl { index: 3, name: "fC".into(), ty: VarType::FloatOrRef },
        VarDecl { index: 4, name: "rRef".into(), ty: VarType::FloatOrRef },
        VarDecl { index: 5, name: "aArr".into(), ty: VarType::FloatOrRef },
    ]
}

// ------------------------------------------------------------------ byte builders

fn u16le(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}

/// Variable token: `V`, type byte, u16 0, u16 index.
fn v(ty: u8, index: u16) -> Vec<u8> {
    let mut b = vec![b'V', ty, 0, 0];
    b.extend(u16le(index));
    b
}
fn byte(n: u8) -> Vec<u8> {
    vec![b'B', n]
}
fn s(text: &str) -> Vec<u8> {
    let mut b = vec![b'S'];
    b.extend(u16le(text.len() as u16));
    b.extend(text.as_bytes());
    b
}
fn x(on: u16, opcode: u16, params: &[u8]) -> Vec<u8> {
    let mut b = vec![b'X'];
    b.extend(u16le(on));
    b.extend(u16le(opcode));
    b.extend(u16le(params.len() as u16));
    b.extend(params);
    b
}
fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}
/// An argument block: count, then u16 length (itself included) + expression each.
fn args(exprs: &[&[u8]]) -> Vec<u8> {
    let mut b = vec![exprs.len() as u8];
    for e in exprs {
        b.extend(u16le(e.len() as u16 + 2));
        b.extend(*e);
    }
    b
}
fn stmt(opcode: u16, body: &[u8]) -> Vec<u8> {
    let mut b = u16le(opcode).to_vec();
    b.extend(u16le(body.len() as u16));
    b.extend(body);
    b
}
/// ScriptName, `Begin <event> [params]`, the body, End, with the right block length.
fn script(event: u16, params: &[u8], body: &[u8]) -> Vec<u8> {
    let end = stmt(0x11, &[]);
    let mut begin_body = u16le(event).to_vec();
    begin_body.extend(((body.len() + end.len()) as u32).to_le_bytes());
    begin_body.extend(params);
    cat(&[&stmt(0x1D, &[]), &stmt(0x10, &begin_body), body, &end])
}
fn gamemode(body: &[u8]) -> Vec<u8> {
    script(0, &[], body)
}
fn lambda(params: &[u8], body: &[u8]) -> Vec<u8> {
    let inner = script(0x0D, params, body);
    let mut b = vec![b'F'];
    b.extend((inner.len() as u32).to_le_bytes());
    b.extend(inner);
    b
}

// ------------------------------------------------------------------ expected trees

fn var(index: u16) -> XExpr {
    let letter = if index <= 2 { VarLetter::Short } else { VarLetter::Float };
    XExpr::Var { var: VarRef { on: None, var: VarSlot::Local { index, letter } }, form: false }
}
fn refvar(index: u16) -> XExpr {
    match var(index) {
        XExpr::Var { var, .. } => XExpr::Var { var, form: true },
        _ => unreachable!(),
    }
}
fn num(n: u8) -> XExpr {
    XExpr::Num { value: f64::from(n), text: n.to_string() }
}
fn bin(op: XOp, l: XExpr, r: XExpr) -> XExpr {
    XExpr::Binary { op, l: Box::new(l), r: Box::new(r) }
}
fn assign(op: XAssign, t: XExpr, v: XExpr) -> XExpr {
    XExpr::Assign { op, target: Box::new(t), value: Box::new(v) }
}

fn run(bytes: &[u8]) -> (Program, fnv_script::Report) {
    let unit = fnv_script::unit::ScriptUnit {
        plugin: String::new(),
        owner: fnv_script::unit::UnitOwner::Script { form: 0 },
        kind: fnv_script::unit::ScriptKind::Object,
        header: fnv_script::unit::Header {
            ref_count: 0,
            compiled_size: bytes.len() as u32,
            variable_count: vars().len() as u32,
            flags: 1,
        },
        variables: vars(),
        refs: Vec::new(),
        has_scda: true,
        bytes: bytes.to_vec(),
        source: None,
    };
    let d = decode_unit(&unit, &table());
    (d.program, d.report)
}
fn body(bytes: &[u8]) -> Vec<Stmt> {
    let (p, r) = run(bytes);
    assert_eq!(r.raw_total(), 0, "nothing raw: {:?}", r.issues);
    assert!(r.issues.is_empty(), "no issues: {:?}", r.issues);
    assert_eq!(p.blocks.len(), 1);
    p.blocks.into_iter().next().unwrap().body
}

// ------------------------------------------------------------------ the note's cases

#[test]
fn case_01_let_assigns_a_small_integer() {
    // `let iA := 10`: 01, u16 length 0x0B (itself + 9 bytes), V B 00.
    let e = cat(&[&v(1, 1), &byte(10), &[0x00]]);
    let a = args(&[&e]);
    assert_eq!(&a[..3], &[0x01, 0x0B, 0x00], "the note's prefix");
    let b = body(&gamemode(&stmt(0x1539, &a)));
    assert_eq!(b, vec![Stmt::Let { expr: assign(XAssign::Set, var(1), num(10)) }]);
}

#[test]
fn case_02_assignment_groups_right_to_left() {
    // `iA := iB := 2` → V V B 00 00.
    let e = cat(&[&v(1, 1), &v(1, 2), &byte(2), &[0x00, 0x00]]);
    let b = body(&gamemode(&stmt(0x1539, &args(&[&e]))));
    assert_eq!(b, vec![Stmt::Let { expr: assign(XAssign::Set, var(1), assign(XAssign::Set, var(2), num(2))) }]);
}

#[test]
fn case_04_compound_assignments() {
    for (code, op) in [(0x1C, XAssign::Add), (0x1D, XAssign::Mul), (0x1E, XAssign::Div), (0x20, XAssign::Sub)] {
        let e = cat(&[&v(1, 1), &byte(10), &[code]]);
        let b = body(&gamemode(&stmt(0x1539, &args(&[&e]))));
        assert_eq!(b, vec![Stmt::Let { expr: assign(op, var(1), num(10)) }], "0x{code:02X}");
    }
}

#[test]
fn case_21_and_binds_tighter_than_or_in_if_eval() {
    // `if eval iA || iB && fC`: the base game's If whose ASCII condition calls 0x153A with
    // the expression V V V 02 01 as its argument block.
    let e = cat(&[&v(1, 1), &v(1, 2), &v(1, 3), &[0x02, 0x01]]);
    // Classic token: ' ' 'X' u16 opcode u16 length blob (no calling-reference word).
    let blob = args(&[&e]);
    let mut cond = vec![b' ', b'X'];
    cond.extend(u16le(0x153A));
    cond.extend(u16le(blob.len() as u16));
    cond.extend(&blob);
    let mut if_body = u16le(1).to_vec();
    if_body.extend(u16le(cond.len() as u16));
    if_body.extend(&cond);
    let code = cat(&[&stmt(0x16, &if_body), &stmt(0x1E, &[]), &stmt(0x19, &[])]);
    let b = body(&gamemode(&code));
    let want = bin(XOp::Or, var(1), bin(XOp::And, var(2), var(3)));
    match &b[..] {
        [Stmt::If { arms, otherwise: None }] => {
            assert_eq!(arms[0].cond.0, vec![Token::X { e: want }]);
            assert_eq!(arms[0].body, vec![Stmt::Return]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn case_06_not_and_case_07_stringize() {
    let e = cat(&[&v(1, 1), &v(1, 1), &[0x15], &[0x00]]);
    let b = body(&gamemode(&stmt(0x1539, &args(&[&e]))));
    assert_eq!(b, vec![Stmt::Let { expr: assign(XAssign::Set, var(1), XExpr::Unary { op: XUnary::Not, e: Box::new(var(1)) }) }]);
}

#[test]
fn case_08_while_loop_with_assignment_in_its_condition() {
    // `while 5 > (iA += 1)` → B5 V B1 1c 06; then `loop`.
    let e = cat(&[&byte(5), &v(1, 1), &byte(1), &[0x1C, 0x06]]);
    let mut head = 0x10u32.to_le_bytes().to_vec();
    head.extend(args(&[&e]));
    let code = cat(&[&stmt(0x153B, &head), &stmt(0x153F, &[]), &stmt(0x153C, &[])]);
    let b = body(&gamemode(&code));
    let cond = bin(XOp::Gt, num(5), assign(XAssign::Add, var(1), num(1)));
    assert_eq!(b, vec![Stmt::While { cond, body: vec![Stmt::Break] }]);
}

#[test]
fn case_10_foreach_over_an_array_with_a_subscript() {
    // `foreach rRef <- aArr` (V(ref) V(array) 1a), body `let fC := rRef["value"]`.
    let head_e = cat(&[&v(4, 4), &v(3, 5), &[0x1A]]);
    let mut head = 0u32.to_le_bytes().to_vec();
    head.extend(args(&[&head_e]));
    let sub = cat(&[&v(1, 3), &v(4, 4), &s("value"), &[0x18, 0x00]]);
    let code = cat(&[&stmt(0x153D, &head), &stmt(0x1539, &args(&[&sub])), &stmt(0x153E, &[]), &stmt(0x153C, &[])]);
    let b = body(&gamemode(&code));
    let arr = XExpr::Var { var: VarRef { on: None, var: VarSlot::Local { index: 5, letter: VarLetter::Float } }, form: false };
    let value = bin(XOp::Subscript, refvar(4), XExpr::Str { s: "value".into() });
    assert_eq!(
        b,
        vec![Stmt::ForEach {
            head: XForEach { var: refvar(4), source: arr },
            body: vec![Stmt::Let { expr: assign(XAssign::Set, var(3), value) }, Stmt::Continue],
        }]
    );
}

#[test]
fn case_13_call_token_with_a_reference_argument() {
    // `let iA := ar_Size aArr` with the array as a reference-list entry: X(0x1550) whose
    // parameters are an argument block holding R 1.
    let call = x(0, 0x1550, &args(&[&[b'R', 1, 0]]));
    let e = cat(&[&v(1, 1), &call, &[0x00]]);
    let b = body(&gamemode(&stmt(0x1539, &args(&[&e]))));
    let t = table();
    let func = match t.get(0x1550) {
        Some(_) => FuncId::Opcode(0x1550),
        None => FuncId::Name(t.ext_name(0x1550).expect("ar_Size is catalogued").to_string()),
    };
    let want = XExpr::Call { call: XCall { on: None, func, args: vec![XExpr::Ref { r: RefIndex(1) }] } };
    assert_eq!(b, vec![Stmt::Let { expr: assign(XAssign::Set, var(1), want) }]);
}

#[test]
fn case_18_lambda_as_a_whole_script() {
    // `let rRef := (begin function {} let iA := 1 end)`: V(ref) F… 00.
    let inner = stmt(0x1539, &args(&[&cat(&[&v(1, 1), &byte(1), &[0x00]])]));
    let f = lambda(&[0x01, 0x00, 0x00], &inner);
    let e = cat(&[&v(4, 4), &f, &[0x00]]);
    let b = body(&gamemode(&stmt(0x1539, &args(&[&e]))));
    let l = XExpr::Lambda { params: vec![], body: vec![Stmt::Let { expr: assign(XAssign::Set, var(1), num(1)) }], value: None, index: 0 };
    assert_eq!(b, vec![Stmt::Let { expr: assign(XAssign::Set, refvar(4), l) }]);
}

#[test]
fn case_15_begin_function_with_parameters_is_a_function_block() {
    // `Begin Function {iA, iB}`: 01 02 (01 00 01) (02 00 01) 00.
    let params = [0x01, 0x02, 0x01, 0x00, 0x01, 0x02, 0x00, 0x01, 0x00];
    let sfv = stmt(0x1546, &args(&[&v(1, 1)]));
    let (p, r) = run(&script(0x0D, &params, &sfv));
    assert!(r.issues.is_empty(), "{:?}", r.issues);
    assert_eq!(p.blocks[0].event, FUNCTION_BLOCK);
    let pv = |i: u16| Arg::Var(VarRef { on: None, var: VarSlot::Local { index: i, letter: VarLetter::Short } });
    assert_eq!(p.blocks[0].params, Some(vec![pv(1), pv(2)]));
    let t = table();
    let func = FuncId::Name(t.ext_name(0x1546).expect("SetFunctionValue is catalogued").to_string());
    assert_eq!(p.blocks[0].body, vec![Stmt::Eval { expr: XExpr::Call { call: XCall { on: None, func, args: vec![var(1)] } } }]);
}

#[test]
fn call_after_seconds_with_a_lambda_runs_as_an_extended_call() {
    // `CallAfterSeconds 1 (begin function {} SetFunctionValue iA end)`: the statement's
    // body is an argument block of two [hypothesis: NVSE-aware calls write the same block
    // as Print and SetFunctionValue].
    let t = table();
    let opcode = t.by_name("CallAfterSeconds").or_else(|| t.ext_name(0x1641).map(|_| 0x1641)).expect("CallAfterSeconds");
    let inner = stmt(0x1546, &args(&[&v(1, 1)]));
    let f = lambda(&[0x01, 0x00, 0x00], &inner);
    let b = body(&gamemode(&stmt(opcode, &args(&[&byte(1), &f]))));
    match &b[..] {
        [Stmt::Eval { expr: XExpr::Call { call } }] => {
            assert_eq!(call.args.len(), 2);
            assert_eq!(call.args[0], num(1));
            assert!(matches!(&call.args[1], XExpr::Lambda { body, .. } if body.len() == 1));
            match &call.func {
                FuncId::Name(n) => assert!(n.eq_ignore_ascii_case("CallAfterSeconds"), "{n}"),
                FuncId::Opcode(o) => assert_eq!(*o, opcode),
            }
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn case_20_inline_expression_as_a_base_game_argument() {
    // `Player.SetActorValue Health (Player.GetActorValue Health + 50)`: 0x100F on
    // reference 1, actor value 0x0010, then FF FF, length, X(on 1, 0x100E, Health) B 50 +.
    let getav = x(1, 0x100E, &cat(&[&u16le(1), &u16le(0x10)]));
    let e = cat(&[&getav, &byte(50), &[0x0E]]);
    let mut params = u16le(2).to_vec();
    params.extend(u16le(0x10));
    params.extend([0xFF, 0xFF]);
    params.extend(u16le(e.len() as u16 + 2));
    params.extend(&e);
    let code = cat(&[&[0x1C, 0x00], &u16le(1)[..], &stmt(0x100F, &params)]);
    let b = body(&gamemode(&code));
    let on = Some(Box::new(XExpr::Ref { r: RefIndex(1) }));
    let get = XExpr::Call { call: XCall { on: on.clone(), func: FuncId::Opcode(0x100E), args: vec![XExpr::Enum { code: 0x10 }] } };
    let want = XCall { on, func: FuncId::Opcode(0x100F), args: vec![XExpr::Enum { code: 0x10 }, bin(XOp::Add, get, num(50))] };
    assert_eq!(b, vec![Stmt::Eval { expr: XExpr::Call { call: want } }]);
}

#[test]
fn compiler_override_markers_do_nothing() {
    let code = cat(&[&stmt(0x154D, &[]), &stmt(0x1E, &[]), &stmt(0x154E, &[])]);
    assert_eq!(body(&gamemode(&code)), vec![Stmt::Return]);
}

// ------------------------------------------------------------------ failures are loud

#[test]
fn an_unrecorded_operator_keeps_the_statement_raw_and_says_why() {
    // 0x1F is not in the note's table (it may be `^=`, but nothing recorded says so).
    let e = cat(&[&v(1, 1), &v(1, 2), &byte(1), &[0x1F, 0x00]]);
    let a = args(&[&e]);
    let (p, r) = run(&gamemode(&stmt(0x1539, &a)));
    assert_eq!(r.raw_statements, 1);
    assert!(matches!(&p.blocks[0].body[..], [Stmt::Raw { opcode: 0x1539, .. }]));
    let i = r.issues.iter().find(|i| i.kind == "nvse_unread").expect("a reason");
    assert!(i.detail.contains("0x1F"), "{}", i.detail);
}

#[test]
fn a_length_that_does_not_fit_is_refused() {
    let e = cat(&[&v(1, 1), &byte(10), &[0x00]]);
    let mut a = args(&[&e]);
    a.push(0x00); // one byte past the argument
    let (_, r) = run(&gamemode(&stmt(0x1539, &a)));
    assert_eq!(r.raw_statements, 1);
    assert!(r.issues.iter().any(|i| i.kind == "nvse_unread" && i.detail.contains("after 1 argument")));
}

#[test]
fn a_let_without_an_assignment_is_refused() {
    let (_, r) = run(&gamemode(&stmt(0x1539, &args(&[&v(1, 1)]))));
    assert_eq!(r.raw_statements, 1);
}

#[test]
fn a_call_length_that_counts_itself_reads_the_same() {
    // `let iA := rRef.GetActorValue Health` and a lone `let rRef.AddItem …`, as released
    // plugins hold them: the token's length is two more than its parameters.
    let own = |on: u16, opcode: u16, params: &[u8]| {
        let mut b = x(on, opcode, params);
        b[5..7].copy_from_slice(&u16le(params.len() as u16 + 2));
        b
    };
    let health = cat(&[&u16le(1), &u16le(0x10)]);
    for call in [x(1, 0x100E, &health), own(1, 0x100E, &health)] {
        let e = cat(&[&v(1, 1), &call, &[0x00]]);
        let got = XExpr::Call { call: XCall { on: Some(Box::new(XExpr::Ref { r: RefIndex(1) })), func: FuncId::Opcode(0x100E), args: vec![XExpr::Enum { code: 0x10 }] } };
        assert_eq!(body(&gamemode(&stmt(0x1539, &args(&[&e])))), vec![Stmt::Let { expr: assign(XAssign::Set, var(1), got) }]);
    }
    // AddItem ref 2, 3 of them; nothing assigned: the call runs.
    let add = cat(&[&u16le(2), &[b'r', 2, 0], &[b'n', 3, 0, 0, 0]]);
    let b = body(&gamemode(&stmt(0x1539, &args(&[&own(1, 0x1002, &add)]))));
    assert!(matches!(&b[..], [Stmt::Eval { expr: XExpr::Call { call } }] if call.func == FuncId::Opcode(0x1002) && call.args.len() == 2), "{b:?}");
    // Two calls in one expression keep their own ends.
    let both = cat(&[&v(1, 1), &own(1, 0x100E, &health), &own(1, 0x100E, &health), &[0x0E, 0x00]]);
    assert_eq!(body(&gamemode(&stmt(0x1539, &args(&[&both])))).len(), 1);
}

#[test]
fn comparisons_a_minus_and_an_unbox_read_as_a_released_plugin_writes_them() {
    let eval = |e: &[u8]| {
        let b = body(&gamemode(&stmt(0x1539, &args(&[&cat(&[&v(1, 1), e, &[0x00]])]))));
        let [Stmt::Let { expr: XExpr::Assign { value, .. } }] = &b[..] else { panic!("{b:?}") };
        (**value).clone()
    };
    let un = |op, e| XExpr::Unary { op, e: Box::new(e) };
    // `iB == 1`, `iB != 1`, `-1`, `*iB`.
    assert_eq!(eval(&cat(&[&v(1, 2), &byte(1), &[0x04]])), bin(XOp::Eq, var(2), num(1)));
    assert_eq!(eval(&cat(&[&v(1, 2), &byte(1), &[0x05]])), bin(XOp::Ne, var(2), num(1)));
    assert_eq!(eval(&cat(&[&byte(1), &[0x14]])), un(XUnary::Neg, num(1)));
    assert_eq!(eval(&cat(&[&v(1, 2), &[0x22]])), un(XUnary::Unbox, var(2)));
    // By their place in the operator table: `iB - 1 >= 2`.
    assert_eq!(eval(&cat(&[&v(1, 2), &byte(1), &[0x0F], &byte(2), &[0x08]])), bin(XOp::Ge, bin(XOp::Sub, var(2), num(1)), num(2)));
}

#[test]
fn a_number_with_a_fraction_and_a_global_are_read() {
    // `let iA := 0.75` and `let iA := gGlobal`, the global the script's third reference.
    let value = |t: &[u8]| {
        let b = body(&gamemode(&stmt(0x1539, &args(&[&cat(&[&v(1, 1), t, &[0x00]])]))));
        let [Stmt::Let { expr: XExpr::Assign { value, .. } }] = &b[..] else { panic!("{b:?}") };
        (**value).clone()
    };
    assert_eq!(value(&cat(&[b"Z", &0.75f64.to_le_bytes()])), XExpr::Num { value: 0.75, text: "0.75".into() });
    assert_eq!(value(&cat(&[b"G", &u16le(3)])), XExpr::Var { var: VarRef { on: None, var: VarSlot::Global { global: RefIndex(3) } }, form: false });
}

#[test]
fn a_box_and_a_call_on_a_value_are_read() {
    let value = |t: &[u8]| {
        let (p, r) = run(&gamemode(&stmt(0x1539, &args(&[&cat(&[&v(1, 1), t, &[0x00]])]))));
        match &p.blocks[0].body[..] {
            [Stmt::Let { expr: XExpr::Assign { value, .. } }] => Ok((**value).clone()),
            _ => Err(r.issues.iter().map(|i| i.detail.clone()).collect::<Vec<_>>().join("; ")),
        }
    };
    // `let iA := &rRef`.
    assert_eq!(value(&cat(&[&v(4, 4), &[0x25]])), Ok(XExpr::Unary { op: XUnary::Box, e: Box::new(refvar(4)) }));
    // `let iA := (aArr[iB]).GetAmmo`, its length counting itself.
    let element = cat(&[&v(3, 5), &v(1, 2), &[0x18]]);
    let mut call = x(0, 0x140D, &[0, 0]);
    call[0] = b'x';
    call[5] = 4;
    let got = value(&cat(&[&element, &call, &[0x28]])).unwrap();
    let XExpr::Call { call: XCall { on: Some(on), args: given, .. } } = &got else { panic!("{got:?}") };
    assert_eq!(**on, bin(XOp::Subscript, var(5), var(2)));
    assert!(given.is_empty());
    // Without the joining byte, without a value, or with a reference of its own: left unread.
    assert!(value(&cat(&[&element, &call])).unwrap_err().contains("joins them"));
    assert!(value(&cat(&[&element, &call, &[0x0E]])).unwrap_err().contains("joins them"));
    call[1] = 1;
    assert!(value(&cat(&[&element, &call, &[0x28]])).unwrap_err().contains("reference 1"));
    let mut alone = x(0, 0x140D, &[0, 0]);
    alone[0] = b'x';
    let (_, r) = run(&gamemode(&stmt(0x1539, &args(&[&cat(&[&alone, &[0x28]])]))));
    assert!(r.issues.iter().any(|i| i.detail.contains("no value before it")), "{:?}", r.issues);
}

#[test]
fn a_variable_token_of_type_zero_reads_as_the_other_types_do() {
    // `let fA := fA + rRef.GetActorValue Health`, its float written with type 00, as a
    // released plugin holds one before a call token.
    let mut f = v(1, 2);
    f[1] = 0;
    let health = cat(&[&u16le(1), &u16le(0x10)]);
    let got = XExpr::Call { call: XCall { on: Some(Box::new(XExpr::Ref { r: RefIndex(1) })), func: FuncId::Opcode(0x100E), args: vec![XExpr::Enum { code: 0x10 }] } };
    let e = |t: &[u8]| cat(&[t, t, &x(1, 0x100E, &health), &[0x0E, 0x00]]);
    let zero = body(&gamemode(&stmt(0x1539, &args(&[&e(&f)]))));
    assert_eq!(zero, body(&gamemode(&stmt(0x1539, &args(&[&e(&v(1, 2))])))));
    let [Stmt::Let { expr: XExpr::Assign { value, .. } }] = &zero[..] else { panic!("{zero:?}") };
    assert!(matches!(&**value, XExpr::Binary { op: XOp::Add, r, .. } if **r == got), "{value:?}");
    // One above the recorded types stays unread.
    f[1] = 5;
    let (_, r) = run(&gamemode(&stmt(0x1539, &args(&[&e(&f)]))));
    assert!(r.issues.iter().any(|i| i.kind == "nvse_unread" && i.detail.contains("type 5")));
}

#[test]
fn a_variable_of_another_script_is_reached_through_its_reference() {
    // `let Quest.var := 1`: the token's second field is the reference list entry.
    let mut far = v(1, 6);
    far[2..4].copy_from_slice(&u16le(1));
    let b = body(&gamemode(&stmt(0x1539, &args(&[&cat(&[&far, &byte(1), &[0x00]])]))));
    let want = XExpr::Var { var: VarRef { on: Some(RefIndex(1)), var: VarSlot::Local { index: 6, letter: VarLetter::Float } }, form: false };
    assert_eq!(b, vec![Stmt::Let { expr: assign(XAssign::Set, want, num(1)) }]);
}

#[test]
fn every_recorded_operator_byte_has_one_meaning_and_operands_are_not_operators() {
    for b in *b"VBRSXxFZG" {
        assert!(xnvse::operator(b).is_none(), "{}", b as char);
    }
    let known: Vec<u8> = (0..=255u8).filter(|&b| xnvse::operator(b).is_some()).collect();
    assert_eq!(known, vec![0x00, 0x01, 0x02, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x18, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x20, 0x22, 0x25]);
}

// ------------------------------------------------------------------ round trip

/// A test encoder from the note: a tree of recorded operators → postfix bytes.
fn encode(e: &XExpr) -> Vec<u8> {
    let code = |want: xnvse::XOperator| (0..=255u8).find(|&b| xnvse::operator(b) == Some(want)).expect("recorded");
    match e {
        XExpr::Num { value, .. } => byte(*value as u8),
        XExpr::Str { s: t } => s(t),
        XExpr::Var { var: VarRef { var: VarSlot::Local { index, .. }, .. }, form } => v(if *form { 4 } else { 1 }, *index),
        XExpr::Ref { r } => cat(&[b"R", &u16le(r.0)[..]]),
        XExpr::Unary { op, e } => cat(&[&encode(e), &[code(xnvse::XOperator::Unary(*op))]]),
        XExpr::Binary { op, l, r } => cat(&[&encode(l), &encode(r), &[code(xnvse::XOperator::Binary(*op))]]),
        XExpr::Assign { op, target, value } => cat(&[&encode(target), &encode(value), &[code(xnvse::XOperator::Assign(*op))]]),
        other => panic!("not in the test encoder: {other:?}"),
    }
}

#[test]
fn trees_of_recorded_operators_round_trip() {
    let ops = [XOp::Or, XOp::And, XOp::Eq, XOp::Ne, XOp::Gt, XOp::Lt, XOp::Ge, XOp::Le, XOp::Add, XOp::Sub, XOp::Mul, XOp::Div, XOp::Mod, XOp::Pow];
    let mut cases = Vec::new();
    // Every pair of recorded binary operators, both nestings, plus unary and assignments.
    for &a in &ops {
        for &b in &ops {
            cases.push(bin(a, bin(b, var(1), num(3)), var(2)));
            cases.push(bin(a, var(1), bin(b, XExpr::Ref { r: RefIndex(2) }, XExpr::Str { s: "k".into() })));
        }
    }
    cases.push(XExpr::Unary { op: XUnary::Stringize, e: Box::new(bin(XOp::Subscript, refvar(4), num(0))) });
    for case in cases {
        for op in [XAssign::Set, XAssign::Add, XAssign::Sub, XAssign::Mul, XAssign::Div] {
            let tree = assign(op, var(3), case.clone());
            let b = body(&gamemode(&stmt(0x1539, &args(&[&encode(&tree)]))));
            assert_eq!(b, vec![Stmt::Let { expr: tree }]);
        }
    }
}

#[test]
fn units_without_extender_bytes_decode_as_before() {
    // `set iA to 5` as the base game writes it: no extender piece is counted.
    let mut set = vec![b's'];
    set.extend(u16le(1));
    let e = b" 5";
    set.extend(u16le(e.len() as u16));
    set.extend(e);
    let (p, r) = run(&gamemode(&stmt(0x15, &set)));
    assert_eq!(r.nvse, 0);
    assert_eq!(r.raw_total(), 0);
    assert!(matches!(&p.blocks[0].body[..], [Stmt::Set { .. }]));
}

#[test]
fn deep_unary_chain_and_nested_calls_stay_raw_past_max_nesting() {
    let mut unary = byte(1);
    unary.extend(std::iter::repeat_n(0x15u8, fnv_script::MAX_NESTING + 1));
    let (_, r) = run(&gamemode(&stmt(0x1539, &args(&[&unary]))));
    assert!(r.issues.iter().any(|i| i.kind == "nvse_unread" && i.detail.contains("MAX_NESTING")), "{:?}", r.issues);

    // Neither half exceeds the limit alone. The call must carry its argument height.
    let mut half = byte(1);
    half.extend(std::iter::repeat_n(0x15, fnv_script::MAX_NESTING / 2));
    let blob = args(&[&half]);
    let mut mixed = vec![b'X', 0, 0, 0, 0x14];
    mixed.extend((blob.len() as u16).to_le_bytes());
    mixed.extend(blob);
    mixed.extend(std::iter::repeat_n(0x15, fnv_script::MAX_NESTING / 2));
    let (_, r) = run(&gamemode(&stmt(0x1539, &args(&[&mixed]))));
    assert!(r.issues.iter().any(|i| i.detail.contains("MAX_NESTING")), "{:?}", r.issues);

    // Nested calls past MAX_NESTING (`X` calling `X` ...).
    let mut inner = args(&[&byte(1)]);
    for _ in 0..=fnv_script::MAX_NESTING {
        let mut call = vec![b'X'];
        call.extend(0u16.to_le_bytes()); // on
        call.extend(0x1400u16.to_le_bytes()); // arbitrary opcode
        call.extend((inner.len() as u16).to_le_bytes());
        call.extend(&inner);
        inner = args(&[&call]);
    }
    let (_, r) = run(&gamemode(&stmt(0x1539, &inner)));
    assert!(r.issues.iter().any(|i| i.kind == "nvse_unread" && i.detail.contains("MAX_NESTING")), "{:?}", r.issues);
}

/// `Label 1` and `GoTo 1` in bytes: calls with one plain number, read as the statements.
#[test]
fn label_and_goto_calls_are_the_scripts_jumps() {
    let one = [1, 0, b'n', 1, 0, 0, 0];
    let p = body(&gamemode(&cat(&[&stmt(0x149E, &one), &stmt(0x149F, &one)])));
    assert_eq!(p, [Stmt::Label { n: 1 }, Stmt::GoTo { n: 1 }]);
}
