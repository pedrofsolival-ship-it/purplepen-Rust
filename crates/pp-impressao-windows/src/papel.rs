//! The choice of the paper for a page, without any function of Windows.

/// The size of a page, in hundredths of an inch, as it is read (a landscape page is wider than high).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pagina {
    /// The width.
    pub largura: i32,
    /// The height.
    pub altura: i32,
}

/// The paper asked from the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    /// A size that the printer has: its number (`DMPAPER_*`).
    Conhecido(i16),
    /// Another size: the narrow and the wide side, in tenths of a millimetre.
    Outro(i16, i16),
}

impl Pagina {
    /// The page is wider than high.
    pub fn ao_baixo(&self) -> bool {
        self.largura > self.altura
    }

    /// The paper for this page: the first size of the printer that matches, or a size of its own. `tamanhos` gives the
    /// number and the sides (tenths of a millimetre) of each size of the printer.
    pub fn papel(&self, tamanhos: &[(i16, i32, i32)]) -> Papel {
        let (estreito, largo) = (self.largura.min(self.altura), self.largura.max(self.altura));
        // To the nearest hundredth of an inch, with one of tolerance: both sizes were rounded.
        let igual = |decimos: i32, centesimos: i32| (f64::from(decimos) / 2.54 - f64::from(centesimos)).abs() <= 1.0;
        if let Some(t) = tamanhos.iter().find(|t| igual(t.1, estreito) && igual(t.2, largo)) {
            return Papel::Conhecido(t.0);
        }
        let decimos = |centesimos: i32| (f64::from(centesimos) * 2.54).round().clamp(1.0, f64::from(i16::MAX)) as i16;
        Papel::Outro(decimos(estreito), decimos(largo))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAMANHOS: [(i16, i32, i32); 3] = [(1, 2159, 2794), (9, 2100, 2970), (8, 2970, 4200)];

    #[test]
    fn as_folhas_normais_sao_as_da_impressora() {
        assert_eq!(Pagina { largura: 827, altura: 1169 }.papel(&TAMANHOS), Papel::Conhecido(9), "A4");
        let a3 = Pagina { largura: 1654, altura: 1169 };
        assert_eq!((a3.papel(&TAMANHOS), a3.ao_baixo()), (Papel::Conhecido(8), true), "A3 landscape");
        assert_eq!(Pagina { largura: 850, altura: 1100 }.papel(&TAMANHOS), Papel::Conhecido(1), "Letter");
    }

    #[test]
    fn as_outras_folhas_tem_a_sua_medida() {
        assert_eq!(Pagina { largura: 1000, altura: 500 }.papel(&TAMANHOS), Papel::Outro(1270, 2540));
        assert_eq!(Pagina { largura: 827, altura: 1169 }.papel(&[]), Papel::Outro(2101, 2969));
    }
}
