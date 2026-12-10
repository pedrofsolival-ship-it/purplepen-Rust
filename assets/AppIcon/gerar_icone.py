#!/usr/bin/env python3
"""Gera o logótipo do Purple Pen (Rust): uma caneta com traço púrpura sobre uma grelha em xadrez laranja.

Fonte única de todos os ícones: os PNG de 16 a 1024 px, o PurplePen.ico, o ícone da janela
(PurplePenBeta.32x32.png) e o fundo do ecrã inicial (crates/pp-core/data/logobkgd.png).

Uso (na raiz do repositório):  python3 assets/AppIcon/gerar_icone.py
Requer o Pillow. O desenho é feito a 4096 px e reduzido, para ter as arestas suavizadas.
"""

import math
import os
import sys

from PIL import Image, ImageDraw, ImageFilter

RAIZ = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
PASTA_ICONES = os.path.join(RAIZ, "assets", "AppIcon")
FUNDO_LOGO = os.path.join(RAIZ, "crates", "pp-core", "data", "logobkgd.png")

# Cores.
LARANJA_ESCURO = (222, 76, 18)
LARANJA_CLARO = (247, 118, 44)
BORDA = (150, 46, 10)
PURPURA = (176, 0, 176)
PURPURA_CLARO = (226, 120, 226)
CORPO = (246, 246, 250)
CORPO_SOMBRA = (200, 202, 212)
ANEL = (120, 124, 138)
CONTORNO = (34, 30, 40)

N = 4096  # lado da tela de desenho
CASAS = 8  # casas da grelha em cada lado


def escala(v):
    """Converte medidas pensadas para 1024 px para a tela de desenho."""
    return v * N / 1024.0


def fundo_xadrez(lado, casas, cor_a, cor_b, raio, borda):
    """Quadrado de cantos arredondados com uma grelha em xadrez e uma borda escura."""
    img = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    xadrez = Image.new("RGBA", (lado, lado), cor_a + (255,))
    d = ImageDraw.Draw(xadrez)
    passo = lado / casas
    for i in range(casas):
        for j in range(casas):
            if (i + j) % 2 == 1:
                d.rectangle([i * passo, j * passo, (i + 1) * passo, (j + 1) * passo], fill=cor_b + (255,))
    mascara = Image.new("L", (lado, lado), 0)
    ImageDraw.Draw(mascara).rounded_rectangle([0, 0, lado - 1, lado - 1], radius=raio, fill=255)
    img.paste(xadrez, (0, 0), mascara)
    ImageDraw.Draw(img).rounded_rectangle(
        [borda / 2, borda / 2, lado - 1 - borda / 2, lado - 1 - borda / 2], radius=raio, outline=BORDA + (255,), width=int(borda)
    )
    return img


def rodar(pontos, angulo, origem):
    """Roda pontos (x ao longo da caneta, y transversal) e desloca-os para a origem (a ponta)."""
    c, s = math.cos(angulo), math.sin(angulo)
    ox, oy = origem
    return [(ox + x * c - y * s, oy + x * s + y * c) for x, y in pontos]


def caneta(d, ponta, angulo):
    """Desenha a caneta: ponta púrpura, anel cinzento, corpo claro e tampa arredondada."""
    contorno = escala(14)

    def poligono(pontos, cor):
        d.polygon(rodar(pontos, angulo, ponta), fill=cor + (255,), outline=CONTORNO + (255,), width=int(contorno))

    # Corpo (de 300 a 880 ao longo do eixo) com a tampa em semicírculo, numa só forma.
    meia = escala(78)
    arco = [
        (escala(880) + meia * math.cos(t), meia * math.sin(t))
        for t in (-math.pi / 2 + math.pi * k / 24 for k in range(25))
    ]
    poligono([(escala(300), -meia)] + arco + [(escala(300), meia)], CORPO)
    # Sombra na metade de baixo do corpo.
    d.polygon(
        rodar(
            [(escala(306), escala(20)), (escala(860), escala(20)), (escala(860), meia - contorno), (escala(306), meia - contorno)],
            angulo,
            ponta,
        ),
        fill=CORPO_SOMBRA + (255,),
    )
    # Anel entre a ponta e o corpo.
    poligono([(escala(230), -escala(70)), (escala(310), -escala(70)), (escala(310), escala(70)), (escala(230), escala(70))], ANEL)
    # Ponta cónica púrpura, com reflexo.
    poligono([(0, 0), (escala(230), -escala(66)), (escala(230), escala(66))], PURPURA)
    d.polygon(rodar([(escala(40), -escala(4)), (escala(200), -escala(48)), (escala(200), -escala(20))], angulo, ponta), fill=PURPURA_CLARO + (255,))


def icone():
    """O ícone a 4096 px."""
    img = fundo_xadrez(N, CASAS, LARANJA_ESCURO, LARANJA_CLARO, escala(190), escala(26))
    d = ImageDraw.Draw(img)
    ponta = (escala(250), escala(790))
    # Traço da caneta: uma curva púrpura com orla branca, da ponta para a direita.
    p0, p1, p2 = (ponta[0] + escala(10), ponta[1] - escala(6)), (escala(560), escala(930)), (escala(880), escala(770))
    curva = [
        ((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0], (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1])
        for t in (k / 200 for k in range(201))
    ]
    for largura, cor in ((escala(92), (255, 255, 255)), (escala(62), PURPURA)):
        for x, y in curva:
            d.ellipse([x - largura / 2, y - largura / 2, x + largura / 2, y + largura / 2], fill=cor + (255,))
    # Sombra suave da caneta.
    sombra = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    caneta(ImageDraw.Draw(sombra), (ponta[0] + escala(22), ponta[1] + escala(22)), -math.radians(48))
    alfa = sombra.split()[3].point(lambda a: int(a * 0.35)).filter(ImageFilter.GaussianBlur(escala(14)))
    preto = Image.new("RGBA", (N, N), (0, 0, 0, 255))
    img = Image.composite(preto, img, alfa)
    caneta(ImageDraw.Draw(img), ponta, -math.radians(48))
    # Só fica visível o que está dentro do quadrado arredondado.
    mascara = Image.new("L", (N, N), 0)
    ImageDraw.Draw(mascara).rounded_rectangle([0, 0, N - 1, N - 1], radius=escala(190), fill=255)
    final = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    final.paste(img, (0, 0), mascara)
    return final


def fundo_ecra_inicial(largura=666, altura=234):
    """O fundo do logótipo do ecrã inicial: um xadrez laranja muito claro, para o texto púrpura se ler bem."""
    img = Image.new("RGBA", (largura, altura), (255, 246, 238, 255))
    d = ImageDraw.Draw(img)
    passo = altura / 6
    for i in range(int(largura / passo) + 1):
        for j in range(6):
            if (i + j) % 2 == 1:
                d.rectangle([i * passo, j * passo, (i + 1) * passo, (j + 1) * passo], fill=(255, 231, 212, 255))
    # Faixa laranja no fundo, a lembrar o ícone.
    d.rectangle([0, altura - altura * 0.06, largura, altura], fill=LARANJA_ESCURO + (255,))
    return img


def main():
    grande = icone()
    tamanhos = [16, 32, 48, 64, 128, 256, 512, 1024]
    for t in tamanhos:
        grande.resize((t, t), Image.LANCZOS).save(os.path.join(PASTA_ICONES, f"PurplePen.{t}x{t}.png"))
    grande.resize((32, 32), Image.LANCZOS).save(os.path.join(PASTA_ICONES, "PurplePenBeta.32x32.png"))
    grande.resize((256, 256), Image.LANCZOS).save(
        os.path.join(PASTA_ICONES, "PurplePen.ico"), sizes=[(t, t) for t in (16, 24, 32, 48, 64, 128, 256)]
    )
    fundo_ecra_inicial().save(FUNDO_LOGO)
    print("Ícones gerados em", PASTA_ICONES, "e fundo em", FUNDO_LOGO, file=sys.stderr)


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--previa":
        icone().resize((512, 512), Image.LANCZOS).save(sys.argv[2])
        fundo_ecra_inicial().save(sys.argv[3])
    else:
        main()
