# Makes cases.tsv: 200,000 made-up texture paths and shapes. Run beside src/vegas_materials.txt.
import random
random.seed(7)
ws=[l.split('#')[0].split() for l in open('src/vegas_materials.txt')]; ws=[w for w in ws if w]
folders=[w[1] for w in ws if w[0]=='folder']; strips=[w[1] for w in ws if w[0]=='strip']
words=[w[1] for w in ws if w[0] in('keyword','pathword')]+[n for w in ws for o in w[3:] if o.startswith('not=') for n in o[4:].split(',')]
rest=['a','wall01','box','nv','misc','ranger','mymod','thing_02','door','trim']
f=open('cases.tsv','w')
for i in range(200000):
    d=random.choice(folders) if random.random()<.5 else 'textures\\'+random.choice(rest+words)+'\\'
    if random.random()<.15: d=random.choice(strips).rstrip('\\')+'\\'+d.split('\\',1)[1]
    for _ in range(random.randint(0,2)): d+=random.choice(rest+words)+'\\'
    s=d+''.join(random.choice(rest+words) for _ in range(random.randint(1,2)))+'.dds'
    if random.random()<.1: s='Data/'+s.replace('\\','/').title()
    mesh=random.choice(rest+words+['','','']).title()+':0'
    b=lambda q:int(random.random()<q)
    f.write('\t'.join(map(str,[s,mesh,b(.05),b(.05),b(.05),b(.3),b(.5),random.choice([.1,.2,.4,.85,1,3]),b(.8),b(.9),random.choice([0,5,14,15,28,40,55,65,100]),random.choice([0,.03,.04,.1,.12,.15,.5]),b(.1)]))+'\n')
