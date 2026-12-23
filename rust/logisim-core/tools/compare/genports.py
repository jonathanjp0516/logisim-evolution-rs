import sys; from gen import *
out=sys.argv[1]; N=int(sys.argv[2]); os.makedirs(out,exist_ok=True)
for f in range(N):
    r=random.Random(f); body=''
    for i in range(300):
        name=r.choice(list(SPEC)); lib,fn=SPEC[name]
        a=fn(r,w(r))
        for k in list(a):
            if r.random()<.1: del a[k]          # exercise defaults
        body+=comp(lib,name,1000+(i%20)*1000,1000+(i//20)*1500,a)
    circs=[]; mb=body
    for s in range(6):
        sb=''
        ca={'appearance':app(r)}; L=['','a','Xy_9','WWWW','iiiJlm']+(['long label','été','~x','1','a__b',' q '] if ca['appearance']!='evolution' else [])
        for k in range(r.randint(0,14)):
            t=r.choice(['input','output'])
            sb+=comp('Wiring','Pin',r.randrange(10,60)*10,r.randrange(10,60)*10,{'facing':r.choice(F),'type':t,'width':w(r),'label':r.choice(L)})
        if r.random()<.5: ca['circuitnamedboxfixedsize']=b(r)
        circs.append(('sub%d%s'%(s,r.choice('xW')*r.randint(0,20)),ca,sb))
    for j in range(24):
        c=r.choice(circs); mb+=comp(None,c[0],1000+j*600,40000,{'facing':r.choice(F)})
    ver=r.choice(['4.0.0','3.9.0','3.6.1','3.0.0','2.7.2'])
    open('%s/p%02d.circ'%(out,f),'w').write(project([('main',{},mb)]+circs,ver=ver))
