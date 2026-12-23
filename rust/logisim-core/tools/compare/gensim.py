import sys; from gen import *
COMB=[n for n in SPEC if n not in SEQ and n not in('Pull Resistor',)]
WEIGHT=[3 if 'Gate' in n else 2 if n in('Splitter','Multiplexer','Bit Extender') else 1 for n in COMB]
class C:
    def __init__(s,r): s.r=r; s.comps=[]; s.i=0; s.nets={}; s.n=0; s.extra=''
    def pos(s):
        i=s.i; s.i+=1; return 2000+(i%12)*1200,2000+(i//12)*1800
    def net(s,w,name=None):
        s.n+=1; name=name or 'n%d'%s.n; s.nets.setdefault(w,[]).append(name); return name
    def add(s,lib,name,a):
        x,y=s.pos(); s.comps.append((lib,name,x,y,a)); return x,y
    def tun(s,x,y,w,label):
        s.extra+=comp('Wiring','Tunnel',x,y,{'width':str(w),'label':label,'facing':s.r.choice(F)})
    def pin(s,w,label,out,net,**kw):
        x,y=s.pos(); s.comps.append(('Wiring','Pin',x,y,{'type':'output' if out else 'input','width':str(w),'label':label,'facing':s.r.choice(F),**kw}))
        s.tun(x,y,w,net)
    def pick(s,w,depth=0):
        r=s.r
        if w in s.nets and (r.random()<.93 or depth>1): return r.choice(s.nets[w])
        src=r.choice([k for k in s.nets if s.nets[k]]); n=r.choice(s.nets[src])
        x,y=s.pos(); out='n%dx'%s.i
        s.comps.append(('Wiring','Bit Extender',x,y,{'in_width':str(src),'out_width':str(w),'type':r.choice(['sign','sign','zero','one'])}))
        s.tun(x,y,w,out); s.tun(x-40,y,src,n); s.nets.setdefault(w,[]).append(out); return out
    def body(s): return ''.join(comp(*c) for c in s.comps)+s.extra
def build(r,name,others,seq,inpins,ncomps,top,widths):
    c=C(r)
    if seq and top:
        x,y=c.pos(); c.comps.append(('Wiring','Clock',x,y,{'highDuration':str(r.choice([1,1,2])),'lowDuration':str(r.choice([1,1,3])),'phaseOffset':str(r.choice([0,0,1]))})); c.tun(x,y,1,'clk')
        x,y=c.pos(); c.comps.append(('Memory','Counter',x,y,{'width':'6','max':'0x18','appearance':'classic'})); c.tun(x-20,y+20,1,'clk'); 
        hx,hy=c.pos(); c.comps.append(('Wiring','Pin',hx,hy,{'type':'output','label':'halt'})); c.tun(hx,hy,1,'hlt'); c.tun(x,y+10,1,'hlt')
        c.nets[6]=['cnt']; c.tun(x,y,6,'cnt')
        for k in range(3):
            w0=r.choice(widths); x,y=c.pos(); c.comps.append(('Memory','Random',x,y,{'width':str(w0),'seed':str(r.randint(1,9999)),'appearance':'classic'}))
            c.tun(x+10,y+40,1,'clk'); c.tun(x+40,y+20,w0,c.net(w0))
        x,y=c.pos(); c.comps.append(('Memory','Random',x,y,{'width':'1','seed':str(r.randint(1,9999)),'appearance':'classic'})); c.tun(x+10,y+40,1,'clk'); c.tun(x+40,y+20,1,c.net(1))
    for i,w0 in enumerate(inpins):
        kw={'behavior':r.choice(['tristate','pullup','pulldown'])} if r.random()<.25 else {}
        n=c.net(w0,'clk' if (seq and not top and i==0) else None)
        c.pin(w0,'i%d'%i,False,n,**kw)
    pal=r.sample(COMB,r.randint(3,8)) if r.random()<.6 else COMB
    for i in range(ncomps):
        if others and r.random()<(.5 if top else .2):
            c.add(None,r.choice(others),{'facing':r.choice(F)})
        else:
            if seq and r.random()<.5: n=r.choice(sorted(SEQ))
            else: n=r.choices(pal,[WEIGHT[COMB.index(p)] for p in pal])[0]
            lib,fn=SPEC[n]; c.add(lib,n,fn(r,str(r.choice(widths))))
    return c
def finish(c,name,circs,attrs,nout,top,seq,outw=None):
    r=c.r; open(TMP,'w').write(project([(name,attrs,c.body())]+circs).replace('<main name="main"/>','<main name="%s"/>'%name))
    P=ports(TMP)[name]; todo=[]
    fixed={(x,y) for l,n,x,y,a in c.comps if n in('Clock','Pin') or n=='Bit Extender' and False}
    done=set()
    import re
    for m in re.finditer(r'loc="\((\d+),(\d+)\)" name="Tunnel"',c.extra): done.add((int(m[1]),int(m[2])))
    clocky=0
    for (n,x,y),ps in P.items():
        if n in('Tunnel','Pin') or (seq and top and (x,y)==(3200,2000)): continue
        ins=[p for p in ps if p[2]!='o' and (p[0],p[1]) not in done]; outs=[p for p in ps if p[2]!='i' and (p[0],p[1]) not in done]
        lab=[]
        for p in ins:
            if p[2]=='b' and r.random()<.5: continue
            if p[3]==0 or r.random()<.05: continue
            if (p[0],p[1]) in done: continue
            done.add((p[0],p[1]))
            use = 'clk' if (seq and p[2]=='i' and p[3]==1 and r.random()<.35) else c.pick(p[3])
            c.tun(p[0],p[1],p[3],use)
        for p in outs:
            if (p[0],p[1]) in done or p[3]==0: continue
            done.add((p[0],p[1]))
            lab.append((p,r.choice(c.nets[p[3]]) if (r.random()<.04 and p[3] in c.nets and 'clk' not in c.nets[p[3]]) else None))
        for p,l in lab: c.tun(p[0],p[1],p[3],l or c.net(p[3]))
    if r.random()<.3:
        for _ in range(2):
            x,y=c.pos(); c.comps.append(('Wiring','Pull Resistor',x,y,{'pull':r.choice('01X')})); w0=r.choice(list(c.nets)); c.tun(x,y,w0,c.nets[w0][-1])
    alln=[(w,n) for w in c.nets for n in c.nets[w]]
    r.shuffle(alln)
    if outw:
        for i,w0 in enumerate(outw): c.pin(w0,'o%d'%i,True,c.pick(w0))
    else:
        for i,(w0,n) in enumerate(alln[:nout]): c.pin(w0,'o%d'%i,True,n)
def make(seed,seq):
    r=random.Random(seed); circs=[]; subs=[]
    widths=r.sample([1,1,2,3,4,5,8,8,16,31,32,33,48,63,64],3)+[1]
    ns=r.choice([0,0,1,2,3])
    for s in range(ns):
        nm='s%d'%s; ins=[1]+[r.choice(widths) for _ in range(r.randint(0,3))]
        c=build(r,nm,subs,seq,ins,r.randint(1,8),False,widths); a={'appearance':r.choice(['classic','logisim_evolution'])}
        finish(c,nm,circs,a,0,False,seq,[r.choice(widths) for _ in range(r.randint(0,3))]); circs.append((nm,a,c.body())); subs.append(nm)
    if seq: ins=[]
    else:
        ins=[];tot=0
        while tot<7 and len(ins)<5:
            w0=r.choice([1,1,2,3,4,5]); 
            if tot+w0<=8: ins.append(w0); tot+=w0
    c=build(r,'main',subs,seq,ins,r.randint(3,20),True,widths); finish(c,'main',circs,{},8,True,seq)
    o=''
    if r.random()<.15: o='  <options>\n    <a name="gateUndefined" val="error"/>\n    <a name="simlimit" val="%d"/>\n    <a name="simrand" val="0"/>\n  </options>\n'%r.choice([1000,50,200])
    return project([('main',{},c.body())]+circs,o)
if __name__=='__main__':
    out,kind,lo,hi=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4]); os.makedirs(out,exist_ok=True)
    TMP='%s/tmp%d.x'%(out,lo)
    for i in range(lo,hi): open('%s/%s%05d.circ'%(out,kind,i),'w').write(make(i if kind=='c' else i+10**6,kind=='s'))
    os.remove(TMP)
