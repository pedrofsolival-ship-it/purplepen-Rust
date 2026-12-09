//! The LZW compression of the OCAD files (`LZWCompression.cs`): 9-bit codes, a hashed string table of 539
//! entries, no table reset, end code 257.

use std::fmt;

/// Bits per code (`BITS`).
const BITS: u32 = 9;
/// Size of the hashed string table (`TABLE_SIZE`).
const TABLE_SIZE: usize = 539;
/// Shift of the character in the hash (`HASHING_SHIFT`).
const HASHING_SHIFT: u32 = BITS - 8;
/// Largest code that can be stored (`MAX_CODE`).
const MAX_CODE: i32 = (1 << BITS) - 1;
/// Mask of one code (`BIT_MASK`).
const BIT_MASK: u64 = (1 << BITS) - 1;
/// The code that marks the end of the stream (`ENDOFFILE_CODE`).
const ENDOFFILE_CODE: i32 = 257;
/// Size of the decoding stack (`decodeStack`).
const DECODE_STACK_SIZE: usize = 4000;

/// The errors of compression and expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LzwError {
    /// The output (or the input, when expanding) buffer is full (`CompressionOutOfSpaceException`).
    OutOfSpace,
    /// The compressed data is corrupt (the `ApplicationException` of `decodeString`).
    CorruptData,
    /// There is nothing to compress (the C# code would index an empty array).
    EmptyInput,
}

impl fmt::Display for LzwError {
    /// Writes the message of the C# exception.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LzwError::OutOfSpace => write!(f, "No space left in buffer for compressed data"),
            LzwError::CorruptData => write!(f, "Fatal error during code expansion."),
            LzwError::EmptyInput => write!(f, "Nothing to compress."),
        }
    }
}

impl std::error::Error for LzwError {}

/// The LZW compressor and expander (`LZWCompression`).
pub struct LzwCompression {
    /// Prefix code of each table entry (`prefixCode`).
    prefix_code: Vec<i32>,
    /// Code of each table entry, -1 when free (`codeValue`).
    code_value: Vec<i32>,
    /// Appended character of each table entry (`appendCharacter`).
    append_character: Vec<u8>,
    /// Stack used to expand a string (`decodeStack`).
    decode_stack: Vec<u8>,
    /// Bits waiting to be written or read (`bitBuffer`).
    bit_buffer: u64,
    /// Number of valid bits in `bit_buffer` (`bitCount`).
    bit_count: u32,
    /// Position in the compressed buffer (`bufferIndex`).
    buffer_index: usize,
}

impl Default for LzwCompression {
    /// Same as [`LzwCompression::new`].
    fn default() -> Self {
        LzwCompression::new()
    }
}

impl LzwCompression {
    /// Creates a compressor with empty tables (`new LZWCompression()`).
    pub fn new() -> LzwCompression {
        LzwCompression {
            prefix_code: vec![0; TABLE_SIZE],
            code_value: vec![0; TABLE_SIZE],
            append_character: vec![0; TABLE_SIZE],
            decode_stack: vec![0; DECODE_STACK_SIZE],
            bit_buffer: 0,
            bit_count: 0,
            buffer_index: 0,
        }
    }

    /// Finds the table slot of the string (`hash_prefix`, `hash_character`): either its entry or a free slot
    /// (`findMatch`).
    fn find_match(&self, hash_prefix: i32, hash_character: u8) -> usize {
        let mut index: i32 = (i32::from(hash_character) << HASHING_SHIFT) ^ hash_prefix;
        let offset: i32 = if index == 0 { 1 } else { TABLE_SIZE as i32 - index };
        loop {
            let slot = index as usize;
            if self.code_value[slot] == -1 {
                break;
            }
            if self.prefix_code[slot] == hash_prefix && self.append_character[slot] == hash_character {
                break;
            }
            index -= offset;
            if index < 0 {
                index += TABLE_SIZE as i32;
            }
        }
        index as usize
    }

    /// Expands `code` onto the decode stack from `buffer_pointer`; returns the position of the last byte
    /// (`decodeString`).
    fn decode_string(&mut self, mut buffer_pointer: usize, mut code: i32) -> Result<usize, LzwError> {
        let mut i = 0;
        while code > 255 {
            let slot = code as usize;
            if slot >= TABLE_SIZE || buffer_pointer >= self.decode_stack.len() {
                return Err(LzwError::CorruptData);
            }
            self.decode_stack[buffer_pointer] = self.append_character[slot];
            buffer_pointer += 1;
            code = self.prefix_code[slot];
            let too_long = i >= 4094 || buffer_pointer >= self.decode_stack.len() - 1;
            i += 1;
            if too_long {
                return Err(LzwError::CorruptData);
            }
        }
        self.decode_stack[buffer_pointer] = code as u8;
        Ok(buffer_pointer)
    }

    /// Writes one code to the output (`putCode`).
    fn put_code(&mut self, code: i32, buffer: &mut [u8]) -> Result<(), LzwError> {
        self.bit_buffer |= (code as u64) << self.bit_count;
        self.bit_count += BITS;
        while self.bit_count >= 8 {
            let byte = (self.bit_buffer & 0xFF) as u8;
            let slot = buffer.get_mut(self.buffer_index).ok_or(LzwError::OutOfSpace)?;
            *slot = byte;
            self.buffer_index += 1;
            self.bit_buffer >>= 8;
            self.bit_count -= 8;
        }
        Ok(())
    }

    /// Reads one code from the input (`getCode`).
    fn get_code(&mut self, buffer: &[u8]) -> Result<i32, LzwError> {
        while self.bit_count < BITS {
            let byte = *buffer.get(self.buffer_index).ok_or(LzwError::OutOfSpace)?;
            self.buffer_index += 1;
            self.bit_buffer |= u64::from(byte) << self.bit_count;
            self.bit_count += 8;
        }
        let code = (self.bit_buffer & BIT_MASK) as i32;
        self.bit_buffer >>= BITS;
        self.bit_count -= BITS;
        Ok(code)
    }

    /// Compresses `buffer_input` into `buffer_output`, which must be large enough (`Compress`). Returns the
    /// number of bytes written (the C# code leaves it in a private field).
    pub fn compress(&mut self, buffer_input: &[u8], buffer_output: &mut [u8]) -> Result<usize, LzwError> {
        let first = *buffer_input.first().ok_or(LzwError::EmptyInput)?;
        self.bit_buffer = 0;
        self.bit_count = 0;
        let mut next_code: i32 = 258;
        self.code_value.fill(-1);
        let mut string_code: i32 = i32::from(first);
        self.buffer_index = 0;

        for &character in &buffer_input[1..] {
            let index = self.find_match(string_code, character);
            if self.code_value[index] != -1 {
                string_code = self.code_value[index];
            } else {
                if next_code <= MAX_CODE {
                    self.code_value[index] = next_code;
                    next_code += 1;
                    self.prefix_code[index] = string_code;
                    self.append_character[index] = character;
                }
                self.put_code(string_code, buffer_output)?;
                string_code = i32::from(character);
            }
        }
        self.put_code(string_code, buffer_output)?;
        self.put_code(ENDOFFILE_CODE, buffer_output)?;
        if self.bit_count > 0 {
            let slot = buffer_output.get_mut(self.buffer_index).ok_or(LzwError::OutOfSpace)?;
            *slot = (self.bit_buffer & 0xFF) as u8;
            self.buffer_index += 1;
        }
        Ok(self.buffer_index)
    }

    /// Expands `input_buffer` into `output_buffer` (`Expand`). Returns the number of bytes written.
    pub fn expand(&mut self, input_buffer: &[u8], output_buffer: &mut [u8]) -> Result<usize, LzwError> {
        self.buffer_index = 0;
        self.bit_buffer = 0;
        self.bit_count = 0;
        let mut output_index = 0usize;
        let mut next_code: i32 = 258;
        self.code_value.fill(-1);

        let old_first = self.get_code(input_buffer)?;
        let mut old_code = old_first;
        let mut character = old_first as u8;
        *output_buffer.get_mut(output_index).ok_or(LzwError::OutOfSpace)? = character;
        output_index += 1;

        loop {
            let new_code = self.get_code(input_buffer)?;
            if new_code == ENDOFFILE_CODE {
                break;
            }
            let mut string_pointer: usize = if new_code >= next_code {
                self.decode_stack[0] = character;
                self.decode_string(1, old_code)?
            } else {
                self.decode_string(0, new_code)?
            };
            character = self.decode_stack[string_pointer];
            loop {
                *output_buffer.get_mut(output_index).ok_or(LzwError::OutOfSpace)? = self.decode_stack[string_pointer];
                output_index += 1;
                if string_pointer == 0 {
                    break;
                }
                string_pointer -= 1;
            }
            if next_code <= MAX_CODE {
                self.prefix_code[next_code as usize] = old_code;
                self.append_character[next_code as usize] = character;
                next_code += 1;
            }
            old_code = new_code;
        }
        Ok(output_index)
    }
}
