//! `MatrixUtil` of `MapModel/MatrixUtil.cs`: basic matrix arithmetic on `double` matrices addressed as
//! `m[row][col]` (LU decomposition, inverse, determinant), taken from J. McCaffrey's blog by the C# code.

use crate::errors::GeneralException;
use pp_dotnet::fixed_point::format_f64;

/// A matrix of `double` stored as rows (`double[][]`).
pub type DMatrix = Vec<Vec<f64>>;

/// The result of the LU decomposition: the combined L and U matrix, the row permutation and the toggle
/// (+1 for an even number of row swaps, -1 for an odd number).
type Decomposition = (DMatrix, Vec<usize>, i32);

/// Creates a matrix of zeros (`MatrixCreate`).
pub fn matrix_create(rows: usize, cols: usize) -> DMatrix {
    vec![vec![0.0; cols]; rows]
}

/// An n by n identity matrix (`MatrixIdentity`).
pub fn matrix_identity(n: usize) -> DMatrix {
    let mut result = matrix_create(n, n);
    for (i, row) in result.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    result
}

/// The matrix as text: each element with `dec` decimals, padded on the left to 8 characters, followed by a
/// space; each row ends with a line break (`MatrixAsString`). The line break is `\r\n`, the
/// `Environment.NewLine` of the Windows reference.
pub fn matrix_as_string(matrix: &[Vec<f64>], dec: usize) -> String {
    let mut s = String::new();
    for row in matrix {
        for value in row {
            s.push_str(&format!("{:>8} ", format_f64(*value, dec)));
        }
        s.push_str("\r\n");
    }
    s
}

/// True when every element of A is within `epsilon` of the element of B (`MatrixAreEqual`); an error when the
/// shapes differ.
pub fn matrix_are_equal(matrix_a: &[Vec<f64>], matrix_b: &[Vec<f64>], epsilon: f64) -> Result<bool, GeneralException> {
    let (a_rows, a_cols) = (matrix_a.len(), matrix_a[0].len());
    let (b_rows, b_cols) = (matrix_b.len(), matrix_b[0].len());
    if a_rows != b_rows || a_cols != b_cols {
        return Err(GeneralException::new("Non-conformable matrices"));
    }
    for i in 0..a_rows {
        for j in 0..a_cols {
            if (matrix_a[i][j] - matrix_b[i][j]).abs() > epsilon {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// The product A times B (`MatrixProduct`); an error when the shapes do not conform.
pub fn matrix_product(matrix_a: &[Vec<f64>], matrix_b: &[Vec<f64>]) -> Result<DMatrix, GeneralException> {
    let (a_rows, a_cols) = (matrix_a.len(), matrix_a[0].len());
    let (b_rows, b_cols) = (matrix_b.len(), matrix_b[0].len());
    if a_cols != b_rows {
        return Err(GeneralException::new("Non-conformable matrices in MatrixProduct"));
    }
    let mut result = matrix_create(a_rows, b_cols);
    for i in 0..a_rows {
        for j in 0..b_cols {
            for k in 0..a_cols {
                result[i][j] += matrix_a[i][k] * matrix_b[k][j];
            }
        }
    }
    Ok(result)
}

/// The product of an n by m matrix and a column vector of m elements (`MatrixVectorProduct`).
pub fn matrix_vector_product(matrix: &[Vec<f64>], vector: &[f64]) -> Result<Vec<f64>, GeneralException> {
    let (m_rows, m_cols) = (matrix.len(), matrix[0].len());
    if m_cols != vector.len() {
        return Err(GeneralException::new("Non-conformable matrix and vector"));
    }
    let mut result = vec![0.0; m_rows];
    for i in 0..m_rows {
        for j in 0..m_cols {
            result[i] += matrix[i][j] * vector[j];
        }
    }
    Ok(result)
}

/// Doolittle LUP decomposition with partial pivoting (`MatrixDecompose`). The result holds L (with ones on the
/// diagonal) and U; the permutation records the row swaps and the toggle is +1 or -1.
#[allow(clippy::needless_range_loop)]
fn matrix_decompose(matrix: &[Vec<f64>]) -> Result<Decomposition, GeneralException> {
    let rows = matrix.len();
    let cols = matrix[0].len();
    if rows != cols {
        return Err(GeneralException::new("Attempt to decompose a non-square m"));
    }
    let n = rows;
    let mut result = matrix_duplicate(matrix);
    let mut perm: Vec<usize> = (0..n).collect();
    let mut toggle = 1;

    for j in 0..n.saturating_sub(1) {
        // Find the largest absolute value in the column.
        let mut col_max = result[j][j].abs();
        let mut p_row = j;
        for i in j + 1..n {
            if result[i][j].abs() > col_max {
                col_max = result[i][j].abs();
                p_row = i;
            }
        }

        if p_row != j {
            // The largest value is not on the pivot: swap the rows and the permutation info.
            result.swap(p_row, j);
            perm.swap(p_row, j);
            toggle = -toggle;
        }

        // If there is a zero on the diagonal, swap with the last row below that has a non-zero in column j.
        if result[j][j] == 0.0 {
            let mut good_row = None;
            for row in j + 1..n {
                if result[row][j] != 0.0 {
                    good_row = Some(row);
                }
            }
            let Some(good_row) = good_row else {
                return Err(GeneralException::new("Cannot use Doolittle's method"));
            };
            result.swap(good_row, j);
            perm.swap(good_row, j);
            toggle = -toggle;
        }

        for i in j + 1..n {
            result[i][j] /= result[j][j];
            for k in j + 1..n {
                result[i][k] -= result[i][j] * result[j][k];
            }
        }
    }
    Ok((result, perm, toggle))
}

/// The inverse of a square matrix (`MatrixInverse`).
#[allow(clippy::needless_range_loop)]
pub fn matrix_inverse(matrix: &[Vec<f64>]) -> Result<DMatrix, GeneralException> {
    let n = matrix.len();
    let mut result = matrix_duplicate(matrix);
    let (lum, perm, _toggle) = matrix_decompose(matrix)?;
    let mut b = vec![0.0; n];
    for i in 0..n {
        for j in 0..n {
            b[j] = if i == perm[j] { 1.0 } else { 0.0 };
        }
        let x = helper_solve(&lum, &b);
        for j in 0..n {
            result[j][i] = x[j];
        }
    }
    Ok(result)
}

/// The determinant of a square matrix (`MatrixDeterminant`).
pub fn matrix_determinant(matrix: &[Vec<f64>]) -> Result<f64, GeneralException> {
    let (lum, _perm, toggle) = matrix_decompose(matrix)?;
    let mut result = f64::from(toggle);
    for (i, row) in lum.iter().enumerate() {
        result *= row[i];
    }
    Ok(result)
}

/// Solves with a decomposed matrix: forward then backward substitution (`HelperSolve`). `b` must already be
/// permuted with the permutation of the decomposition.
fn helper_solve(lu_matrix: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = lu_matrix.len();
    let mut x = b.to_vec();
    for i in 1..n {
        let mut sum = x[i];
        for j in 0..i {
            sum -= lu_matrix[i][j] * x[j];
        }
        x[i] = sum;
    }
    x[n - 1] /= lu_matrix[n - 1][n - 1];
    for i in (0..n.saturating_sub(1)).rev() {
        let mut sum = x[i];
        for j in i + 1..n {
            sum -= lu_matrix[i][j] * x[j];
        }
        x[i] = sum / lu_matrix[i][i];
    }
    x
}

/// Solves A x = b (`SystemSolve`, private in the C# code).
pub fn system_solve(a: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, GeneralException> {
    let n = a.len();
    let (lu_matrix, perm, _toggle) = matrix_decompose(a)?;
    let bp: Vec<f64> = (0..n).map(|i| b[perm[i]]).collect();
    Ok(helper_solve(&lu_matrix, &bp))
}

/// A copy of the matrix (`MatrixDuplicate`).
pub fn matrix_duplicate(matrix: &[Vec<f64>]) -> DMatrix {
    matrix.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 by 3 matrix with a known inverse and determinant.
    fn sample() -> DMatrix {
        vec![vec![3.0, 0.0, 2.0], vec![2.0, 0.0, -2.0], vec![0.0, 1.0, 1.0]]
    }

    /// Create, identity, product and vector product.
    #[test]
    fn basic_operations() {
        assert_eq!(matrix_create(2, 3), vec![vec![0.0; 3]; 2]);
        let id = matrix_identity(3);
        assert_eq!(matrix_product(&sample(), &id).unwrap(), sample());
        assert_eq!(matrix_vector_product(&sample(), &[1.0, 2.0, 3.0]).unwrap(), vec![9.0, -4.0, 5.0]);
        assert!(matrix_vector_product(&sample(), &[1.0]).is_err());
        assert!(matrix_product(&sample(), &matrix_create(2, 2)).is_err());
        assert!(matrix_are_equal(&sample(), &matrix_create(2, 2), 1e-9).is_err());
        assert!(matrix_are_equal(&sample(), &sample(), 0.0).unwrap());
    }

    /// Inverse times the matrix is the identity; the determinant of the sample is 10.
    #[test]
    fn inverse_and_determinant() {
        let inv = matrix_inverse(&sample()).unwrap();
        let prod = matrix_product(&sample(), &inv).unwrap();
        assert!(matrix_are_equal(&prod, &matrix_identity(3), 1e-12).unwrap());
        assert!((matrix_determinant(&sample()).unwrap() - 10.0).abs() < 1e-12);
    }

    /// A singular matrix cannot be decomposed; a zero diagonal is repaired by a swap.
    #[test]
    fn singular_and_pivot() {
        let singular = vec![vec![1.0, 2.0, 3.0], vec![2.0, 4.0, 6.0], vec![1.0, 1.0, 1.0]];
        assert!(matrix_determinant(&singular).unwrap().abs() < 1e-12);
        let zero_col = vec![vec![0.0, 1.0], vec![0.0, 1.0]];
        assert!(matrix_inverse(&zero_col).is_err());
        let swap = vec![vec![0.0, 1.0], vec![1.0, 0.0]];
        assert_eq!(matrix_determinant(&swap).unwrap(), -1.0);
        assert!(matrix_determinant(&[vec![1.0, 2.0, 3.0]]).is_err());
    }

    /// Solving A x = b, and the text form.
    #[test]
    fn solve_and_text() {
        let x = system_solve(&sample(), &[7.0, -2.0, 4.0]).unwrap();
        let back = matrix_vector_product(&sample(), &x).unwrap();
        assert!(back.iter().zip([7.0, -2.0, 4.0]).all(|(p, q)| (p - q).abs() < 1e-12));
        assert_eq!(matrix_as_string(&[vec![1.0, -2.5]], 2), "    1.00    -2.50 \r\n");
    }
}
