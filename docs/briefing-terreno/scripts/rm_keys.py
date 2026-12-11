import re,glob,sys
S='/tmp/claude-0/s/384641461942/scratchpad/'
keys=set(open(S+'keys.txt').read().split())
pairs=set()
import re
s=open('crates/pp-core/src/textos/gerados/neutro.rs').read()
for a,b in re.findall(r'\(\s*"([^"]+)",\s*"([^"]+)",',s):
    if b in keys: pairs.add((a,b))
assert len(pairs)==43
total=0
for f in sorted(glob.glob('crates/pp-core/src/textos/gerados/*.rs')):
    if f.endswith('mod.rs'): continue
    lines=open(f).read().split('\n'); out=[]; i=0; removed=0
    while i<len(lines):
        l=lines[i]
        if l.startswith('    (') :
            j=i
            if l.rstrip().endswith('),') and l.strip()!='(':
                pass
            else:
                while lines[j]!='    ),': j+=1
            block='\n'.join(lines[i:j+1])
            m=re.match(r'\s*\(\s*"([^"]+)",\s*"([^"]+)",',block)
            if not m: sys.exit(f'{f}:{i+1} unparsed {block[:80]}')
            if (m.group(1),m.group(2)) in pairs:
                removed+=1
            else:
                out.extend(lines[i:j+1])
            i=j+1; continue
        out.append(l); i+=1
    open(f,'w').write('\n'.join(out))
    total+=removed
    print(f.split('/')[-1],removed)
print('total',total)
