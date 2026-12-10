#!/usr/bin/env python3
"""Gera o logótipo do Purple Pen (Rust): a caneta do logótipo original, toda a branco, sobre um quadrado arredondado
num vermelho-alaranjado sóbrio, com as linhas finas de uma grelha de construção.

Fonte única de todos os ícones: os PNG de 16 a 1024 px, o PurplePen.ico, o ícone da janela
(PurplePenBeta.32x32.png) e o fundo do ecrã inicial (crates/pp-core/data/logobkgd.png). A caneta vem de
fonte/PurplePen-original.1024x1024.png (o ícone do Purple Pen original): os contornos escuros passam a cortes
transparentes e o resto passa a branco.

Uso (na raiz do repositório):  python3 assets/AppIcon/gerar_icone.py [--variante centrada|sangrada]
Requer o Pillow. O desenho é feito a 2048 px e reduzido, para ter as arestas suavizadas.
"""

import math
import os
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter

RAIZ = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
PASTA_ICONES = os.path.join(RAIZ, "assets", "AppIcon")
CANETA_ORIGINAL = os.path.join(PASTA_ICONES, "fonte", "PurplePen-original.1024x1024.png")
FUNDO_LOGO = os.path.join(RAIZ, "crates", "pp-core", "data", "logobkgd.png")

N = 2048  # lado da tela de desenho
# Vermelho-alaranjado sóbrio, em gradiente de cima para baixo.
COR_CIMA = (204, 96, 76)
COR_BAIXO = (170, 68, 52)
# Branco da caneta, em gradiente muito leve de cima para baixo.
BRANCO_CIMA = (255, 255, 255)
BRANCO_BAIXO = (240, 226, 222)
# Púrpura do traço da caneta (sóbrio, mas marcante sobre o fundo) e a orla branca que o separa do fundo.
PURPURA_TRACO = (150, 38, 160)
ORLA_TRACO = 0.012  # largura da orla, em fração do lado
# Limiar do canal mais forte abaixo do qual um píxel da caneta original é contorno (fica transparente): o preto dos
# contornos é escuro nos três canais, o púrpura do traço e o cinzento do corpo não.
LIMIAR_CONTORNO = 80


def superelipse(lado, margem, expoente=5.0):
    """Máscara de um quadrado de cantos contínuos (superelipse), com uma margem em cada lado."""
    mascara = Image.new("L", (lado, lado), 0)
    raio = (lado - 2 * margem) / 2
    centro = lado / 2
    pontos = []
    for k in range(720):
        t = 2 * math.pi * k / 720
        c, s = math.cos(t), math.sin(t)
        x = centro + raio * math.copysign(abs(c) ** (2 / expoente), c)
        y = centro + raio * math.copysign(abs(s) ** (2 / expoente), s)
        pontos.append((x, y))
    ImageDraw.Draw(mascara).polygon(pontos, fill=255)
    return mascara


def gradiente(lado, cima, baixo):
    """Imagem com um gradiente vertical entre duas cores."""
    faixa = Image.new("RGBA", (1, lado))
    for y in range(lado):
        t = y / (lado - 1)
        faixa.putpixel((0, y), tuple(int(round(a + (b - a) * t)) for a, b in zip(cima, baixo)) + (255,))
    return faixa.resize((lado, lado))


def grelha(lado, margem):
    """As linhas finas da grelha de construção: verticais, horizontais, diagonais e dois círculos."""
    camada = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    d = ImageDraw.Draw(camada)
    cor = (255, 255, 255, 56)
    largura = max(1, round(lado / 512))
    a, b = margem, lado - margem
    for f in (0.30, 0.5, 0.70):
        p = a + (b - a) * f
        d.line([(p, a), (p, b)], fill=cor, width=largura)
        d.line([(a, p), (b, p)], fill=cor, width=largura)
    d.line([(a, a), (b, b)], fill=cor, width=largura)
    d.line([(a, b), (b, a)], fill=cor, width=largura)
    c = lado / 2
    for r in (0.40, 0.20):
        r *= b - a
        d.ellipse([c - r, c - r, c + r, c + r], outline=cor, width=largura)
    return camada


def caneta_branca(lado):
    """A caneta original toda a branco, com os contornos como cortes transparentes e o traço a púrpura, no tamanho
    `lado`. O traço é a parte púrpura saturada do original (canal verde quase nulo); a ponta lilás fica branca."""
    original = Image.open(CANETA_ORIGINAL).convert("RGBA").resize((lado, lado), Image.LANCZOS)
    r, g, b, a = original.split()
    maximo = ImageChops.lighter(ImageChops.lighter(r, g), b)
    # Os contornos escuros deixam de fazer parte da forma; a passagem é suave para não serrilhar.
    lim = LIMIAR_CONTORNO
    corpo = maximo.point(lambda v: 0 if v < lim - 20 else (255 if v > lim + 20 else int((v - lim + 20) * 255 / 40)))
    alfa = ImageChops.multiply(a, corpo)
    branco = gradiente(lado, BRANCO_CIMA, BRANCO_BAIXO)
    branco.putalpha(alfa)

    # O traço: púrpura saturado (verde baixo, vermelho e azul altos), com uma orla branca à volta.
    verde_baixo = g.point(lambda v: 255 if v < 40 else (0 if v > 70 else int((70 - v) * 255 / 30)))
    vermelho_azul = ImageChops.darker(r, b).point(lambda v: 255 if v > 140 else 0)
    traco = ImageChops.multiply(ImageChops.multiply(verde_baixo, vermelho_azul), a)
    tamanho = max(3, int(lado * ORLA_TRACO) | 1)
    orla = traco.filter(ImageFilter.MaxFilter(tamanho)).filter(ImageFilter.GaussianBlur(1))
    camada = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    branca = Image.new("RGBA", (lado, lado), BRANCO_BAIXO + (255,))
    branca.putalpha(orla)
    camada.alpha_composite(branca)
    camada.alpha_composite(branco)
    purpura = Image.new("RGBA", (lado, lado), PURPURA_TRACO + (255,))
    purpura.putalpha(traco)
    camada.alpha_composite(purpura)
    return camada


def icone(variante="sangrada"):
    """O ícone a N px. `centrada`: a caneta reduzida no meio; `sangrada`: a caneta a sair pelos lados, como no original."""
    margem = round(N * 0.035)
    forma = superelipse(N, margem)
    img = gradiente(N, COR_CIMA, COR_BAIXO)
    img.alpha_composite(grelha(N, margem))

    if variante == "sangrada":
        caneta = caneta_branca(N)
        posicao = (0, 0)
    else:
        lado = round(N * 0.74)
        caneta = caneta_branca(lado)
        posicao = ((N - lado) // 2 + round(N * 0.01), (N - lado) // 2 + round(N * 0.02))
    camada = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    camada.paste(caneta, posicao, caneta)
    # Sombra suave por baixo da caneta.
    sombra_alfa = camada.split()[3].point(lambda v: int(v * 0.30)).filter(ImageFilter.GaussianBlur(N / 90))
    sombra = Image.new("RGBA", (N, N), (90, 20, 10, 0))
    sombra.putalpha(sombra_alfa)
    img.alpha_composite(sombra, (0, round(N / 120)))
    img.alpha_composite(camada)

    # Relevo do quadrado: brilho na orla de cima e sombra na de baixo.
    orla = forma.filter(ImageFilter.GaussianBlur(N / 200))
    interior = forma.filter(ImageFilter.MinFilter(9)).filter(ImageFilter.GaussianBlur(N / 100))
    aresta = ImageChops.subtract(orla, interior)
    brilho = Image.new("RGBA", (N, N), (255, 255, 255, 0))
    brilho.putalpha(ImageChops.multiply(aresta, gradiente(N, (110,) * 3, (0,) * 3).convert("L")))
    img.alpha_composite(brilho)

    final = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    final.paste(img, (0, 0), forma)
    return final


def fundo_ecra_inicial(largura=666, altura=234):
    """O fundo do logótipo do ecrã inicial: o tom do ícone muito claro e liso, para o texto púrpura se ler bem, com
    uma faixa da cor do ícone em baixo."""
    img = gradiente(max(largura, altura), (252, 242, 238), (246, 228, 222)).resize((largura, altura))
    d = ImageDraw.Draw(img)
    d.rectangle([0, altura - altura * 0.05, largura, altura], fill=COR_BAIXO + (255,))
    return img


def main(variante="sangrada"):
    grande = icone(variante)
    for t in (16, 32, 48, 64, 128, 256, 512, 1024):
        grande.resize((t, t), Image.LANCZOS).save(os.path.join(PASTA_ICONES, f"PurplePen.{t}x{t}.png"))
    grande.resize((32, 32), Image.LANCZOS).save(os.path.join(PASTA_ICONES, "PurplePenBeta.32x32.png"))
    grande.resize((256, 256), Image.LANCZOS).save(
        os.path.join(PASTA_ICONES, "PurplePen.ico"), sizes=[(t, t) for t in (16, 24, 32, 48, 64, 128, 256)]
    )
    fundo_ecra_inicial().save(FUNDO_LOGO)
    print("Ícones gerados em", PASTA_ICONES, "e fundo em", FUNDO_LOGO, file=sys.stderr)


if __name__ == "__main__":
    argumentos = sys.argv[1:]
    variante = "sangrada"
    if "--variante" in argumentos:
        variante = argumentos[argumentos.index("--variante") + 1]
    if "--previa" in argumentos:
        i = argumentos.index("--previa")
        icone(variante).resize((512, 512), Image.LANCZOS).save(argumentos[i + 1])
    else:
        main(variante)
