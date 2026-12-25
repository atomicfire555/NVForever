#![allow(dead_code)]
mod authored { pub fn physical_pbr() -> bool { true } }
mod vegas_materials;
#[cfg(test)] #[test] fn oracle(){ use vegas_materials::*; use std::fmt::Write; let (t,_)=Table::parse(include_str!("vegas_materials.txt")); let mut o=String::new();
 for l in std::fs::read_to_string("cases.tsv").unwrap().lines(){ let v:Vec<&str>=l.split('\t').collect(); let on=|i:usize|v[i]=="1"; let f=|i:usize|v[i].parse::<f32>().unwrap();
 let s=Signals{name:v[1],window:on(2),refraction:on(3),decal:on(4),env:on(5).then(||(f(7),on(6))),specular:on(8),material:on(9).then(||(f(10),f(11))),emissive:on(12)};
 writeln!(o,"{}",t.resolve(v[0],&s).name).unwrap(); } std::fs::write("rust.txt",o).unwrap(); }

/// The menu's values that vegas_materials.rs asks for, as they start without the menu: the
/// reflections are off, so no texture's name changes its rule.
pub mod vegas_values {
    pub enum P {
        MirrorOn,
        MirrorKnown,
    }

    impl P {
        pub fn on(self) -> bool {
            false
        }

        pub fn v(self) -> f32 {
            0.0
        }
    }

    pub fn text(_section: &str, _key: &str) -> String {
        String::new()
    }
}
