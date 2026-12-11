import re, sys, glob
base = sys.argv[1]
TUPLE = re.compile(r'    \(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",?\s*\),\n', re.S)
REMOVE = lambda st, k: False

NEW_EN = {
 ("UIText","RouteChoiceBar_draw"): "Draw Route",
 ("UIText","RouteChoiceBar_select"): "Select Route",
 ("UIText","RouteChoiceBar_show"): "Show Routes",
}
NEW_PT = {
 ("UIText","RouteChoiceBar_draw"): "Desenhar rota",
 ("UIText","RouteChoiceBar_select"): "Selecionar rota",
 ("UIText","RouteChoiceBar_show"): "Mostrar rotas",
}
def esc(v): return v.replace('\\','\\\\').replace('"','\\"')

def fmt(st,k,v):
    line = f'    ("{st}", "{k}", "{esc(v)}"),\n'
    if len(line) <= 121:
        return line
    return f'    (\n        "{st}",\n        "{k}",\n        "{esc(v)}",\n    ),\n'

for path in [f"{base}/neutro.rs", f"{base}/pt.rs"]:
    if path.endswith("mod.rs"): continue
    s = open(path, encoding="utf-8").read()
    start = s.index("&[\n") + 3
    end = s.rindex("];")
    body = s[start:end]
    entries = []
    pos = 0
    for m in TUPLE.finditer(body):
        assert m.start() == pos, (path, body[pos:m.start()][:200])
        pos = m.end()
        entries.append((m.group(1), m.group(2), m.group(0)))
    assert pos == len(body), (path, body[pos:pos+200])
    before = len(entries)
    entries = [e for e in entries if not REMOVE(e[0], e[1])]
    removed = before - len(entries)
    new = NEW_EN if path.endswith("neutro.rs") else NEW_PT if path.endswith("/pt.rs") else {}
    if path.endswith("neutro.rs") or path.endswith("/pt.rs"):
        d = {(a,b): t for a,b,t in entries}
        for (st,k),v in new.items():
            d[(st,k)] = fmt(st,k,v)
        entries = [(a,b,d[(a,b)]) for (a,b) in d]
    elif removed:
        pass
    keys = [(a,b) for a,b,_ in entries]
    entries.sort(key=lambda e: (e[0].encode(), e[1].encode()))
    s = s[:start] + "".join(t for _,_,t in entries) + s[end:]
    open(path, "w", encoding="utf-8").write(s)
    print(path, "removed", removed, "total", len(entries))
