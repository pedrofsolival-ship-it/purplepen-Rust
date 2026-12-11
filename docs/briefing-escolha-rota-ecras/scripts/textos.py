import re, sys, glob
base = sys.argv[1]
TUPLE = re.compile(r'    \(\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",\s*"((?:[^"\\]|\\.)*)",?\s*\),\n', re.S)
REMOVE = lambda st, k: k.startswith("DistanceClimb_") or k in ("ChangeLegRouteClimb", "MainFrame_radioButtonDistanceClimb_Text")

NEW_EN = {
 ("CommandNameText","AddLegRoute"): "Add Route Choice",
 ("CommandNameText","RemoveLegRoute"): "Delete Route Choice",
 ("CommandNameText","ChangeLegRoute"): "Change Route Choice",
 ("CommandNameText","SetBestLegRoute"): "Mark Best Route",
 ("CommandNameText","ChangeRouteChoiceLength"): "Change Course Length Measure",
 ("SelectionDescriptionText","RouteChoiceLength"): "Along Route Choices:",
 ("SelectionDescriptionText","StraightLength"): "Along Leg Lines:",
 ("StatusBarText","SelectingRouteChoice"): "Click a route choice line to select it. Drag a point to move it or to add one; right-click a point to delete it; Delete removes the route. Esc ends.",
 ("StatusBarText","SelectedRouteChoice"): "Route {0} of {1}: {2}  |  best route: {3}  |  leg line: {4}",
 ("UIText","MainFrame_routeChoiceMenu_Text"): "_Route Choice",
 ("UIText","MainFrame_addRouteChoiceMenu_Text"): "_Draw Route Choice",
 ("UIText","MainFrame_selectRouteChoiceMenu_Text"): "_Select Route Choice Line",
 ("UIText","MainFrame_setBestRouteChoiceMenu_Text"): "Mark as _Best Route",
 ("UIText","MainFrame_deleteRouteChoiceMenu_Text"): "D_elete Route Choice",
 ("UIText","MainFrame_showRouteChoicesMenu_Text"): "S_how Route Choices",
 ("UIText","MainFrame_routeChoiceLengthMenu_Text"): "Course _Length Along Route Choices",
 ("UIText","MainFrame_addRouteChoiceToolStripButton_ToolTipText"): "Draw Route Choice on the Selected Leg (Ctrl+R)",
 ("UIText","MainFrame_selectRouteChoiceToolStripButton_ToolTipText"): "Select Route Choice Line (Ctrl+Shift+R)",
 ("UIText","MainFrame_showRouteChoicesToolStripButton_ToolTipText"): "Show or Hide Route Choices",
}
NEW_PT = {
 ("CommandNameText","AddLegRoute"): "Adicionar escolha de rota",
 ("CommandNameText","RemoveLegRoute"): "Apagar escolha de rota",
 ("CommandNameText","ChangeLegRoute"): "Alterar escolha de rota",
 ("CommandNameText","SetBestLegRoute"): "Marcar melhor rota",
 ("CommandNameText","ChangeRouteChoiceLength"): "Alterar a medição do comprimento do percurso",
 ("SelectionDescriptionText","RouteChoiceLength"): "Pela escolha de rota",
 ("SelectionDescriptionText","StraightLength"): "Pelas linhas das pernadas",
 ("StatusBarText","SelectingRouteChoice"): "Clique numa linha de rota para a selecionar. Arraste um ponto para o mover ou para acrescentar um; clique com o botão direito num ponto para o apagar; Delete apaga a rota. Esc termina.",
 ("StatusBarText","SelectedRouteChoice"): "Rota {0} de {1}: {2}  |  melhor rota: {3}  |  linha da pernada: {4}",
 ("UIText","MainFrame_routeChoiceMenu_Text"): "Escolha de _rota",
 ("UIText","MainFrame_addRouteChoiceMenu_Text"): "_Desenhar escolha de rota",
 ("UIText","MainFrame_selectRouteChoiceMenu_Text"): "_Selecionar linha de rota",
 ("UIText","MainFrame_setBestRouteChoiceMenu_Text"): "Marcar como _melhor rota",
 ("UIText","MainFrame_deleteRouteChoiceMenu_Text"): "_Apagar escolha de rota",
 ("UIText","MainFrame_showRouteChoicesMenu_Text"): "_Mostrar escolhas de rota",
 ("UIText","MainFrame_routeChoiceLengthMenu_Text"): "_Comprimento do percurso pela escolha de rota",
 ("UIText","MainFrame_addRouteChoiceToolStripButton_ToolTipText"): "Desenhar escolha de rota na pernada selecionada (Ctrl+R)",
 ("UIText","MainFrame_selectRouteChoiceToolStripButton_ToolTipText"): "Selecionar linha de rota (Ctrl+Shift+R)",
 ("UIText","MainFrame_showRouteChoicesToolStripButton_ToolTipText"): "Mostrar ou ocultar as escolhas de rota",
}

def esc(v): return v.replace('\\','\\\\').replace('"','\\"')

def fmt(st,k,v):
    line = f'    ("{st}", "{k}", "{esc(v)}"),\n'
    if len(line) <= 121:
        return line
    return f'    (\n        "{st}",\n        "{k}",\n        "{esc(v)}",\n    ),\n'

for path in sorted(glob.glob(f"{base}/*.rs")):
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
