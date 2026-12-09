//! The OCAD parameter strings (`OcadParamString` and `OcadParamStringDictionary` of `OcadFileFormat.cs`):
//! texts made of a first field and tab separated fields, each with a one character code.

use super::binary::{FastBinaryReader, OcadFileFormatException, OcadResult, OcadWriter};
use super::format::{OcadStIndex, ocad_string_param};
use std::collections::HashMap;

/// A parameter string: a first field and fields with a code and a value (`OcadParamString`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadParamString {
    /// `StType`, the type of the string.
    pub st_type: i32,
    /// `ObjIndex`.
    pub obj_index: i32,
    /// `firstField`.
    pub first_field: Option<String>,
    /// `codes`: the first character of each field after the first.
    pub codes: Vec<char>,
    /// `values`: the rest of each of those fields; `None` when the field has only a code.
    pub values: Vec<Option<String>>,
}

impl OcadParamString {
    /// The number of characters to store, not counting the final NUL (`CharacterCount`).
    pub fn character_count(&self) -> usize {
        let mut count = self.first_field.as_ref().map_or(0, |f| f.encode_utf16().count());
        for i in 0..self.codes.len() {
            count += 2;
            if let Some(Some(v)) = self.values.get(i) {
                count += v.encode_utf16().count();
            }
        }
        count
    }

    /// The File Information string ignores tabs and puts everything into the first field (`IgnoreTabs`).
    fn ignore_tabs(st_type: i32) -> bool {
        st_type == ocad_string_param::FILE_INFO
    }

    /// Reads the string of an index entry (`Read`).
    pub fn read(reader: &mut FastBinaryReader, index: &OcadStIndex) -> OcadResult<OcadParamString> {
        reader.seek(i64::from(index.pos))?;
        let chars = reader.read_chars(index.len)?;
        let mut s = OcadParamString { st_type: index.st_type, obj_index: index.obj_index, ..Default::default() };
        s.parse_characters(&chars);
        Ok(s)
    }

    /// Creates a string from its text (`CreateFromString`).
    pub fn create_from_string(string_type: i32, object_index: i32, text: &str) -> OcadParamString {
        let chars: Vec<char> = text.chars().collect();
        let mut s = OcadParamString { st_type: string_type, obj_index: object_index, ..Default::default() };
        s.parse_characters(&chars);
        s
    }

    /// Splits the characters into the first field and the code and value fields (`ParseCharacters`).
    fn parse_characters(&mut self, chars: &[char]) {
        let len = chars.len();
        if OcadParamString::ignore_tabs(self.st_type.abs()) {
            let length = chars.iter().position(|&c| c == '\0').unwrap_or(len);
            self.first_field = Some(chars[..length].iter().collect());
            self.codes = Vec::new();
            self.values = Vec::new();
            return;
        }
        self.codes = Vec::new();
        self.values = Vec::new();
        let mut i = 0;
        while i < len && chars[i] != '\0' && chars[i] != '\t' {
            i += 1;
        }
        self.first_field = Some(chars[..i].iter().collect());
        if i < len && chars[i] != '\0' {
            i += 1;
        }
        while i < len && chars[i] != '\0' {
            let start = i;
            while i < len && chars[i] != '\0' && chars[i] != '\t' {
                i += 1;
            }
            self.codes.push(chars[start]);
            if i > start {
                self.values.push(Some(chars[start + 1..i].iter().collect()));
            } else {
                self.values.push(None);
            }
            if i >= len || chars[i] == '\0' {
                break;
            }
            i += 1;
        }
    }

    /// Writes the string in `total_chars` characters, padded with NULs (`Write`).
    pub fn write(&self, writer: &mut OcadWriter, total_chars: usize) -> OcadResult<()> {
        let chars = self.as_chars(total_chars)?;
        writer.write_chars(&chars);
        Ok(())
    }

    /// The characters of the string in an array of `total_chars` characters, padded with NULs (`AsChars`).
    /// A size too small for the text is an error (an exception in C#).
    pub fn as_chars(&self, total_chars: usize) -> OcadResult<Vec<char>> {
        let mut chars: Vec<char> = Vec::with_capacity(total_chars);
        if let Some(f) = &self.first_field {
            chars.extend(f.chars());
        }
        for (i, code) in self.codes.iter().enumerate() {
            chars.push('\t');
            chars.push(*code);
            if let Some(Some(v)) = self.values.get(i) {
                chars.extend(v.chars());
            }
        }
        if chars.len() > total_chars {
            return Err(OcadFileFormatException::new("Parameter string is longer than its field."));
        }
        chars.resize(total_chars, '\0');
        Ok(chars)
    }

    /// The text of the string (`AsString`).
    pub fn as_string(&self) -> OcadResult<String> {
        Ok(self.as_chars(self.character_count())?.into_iter().collect())
    }
}

/// All the parameter strings of a file, in lists by type (`OcadParamStringDictionary`).
#[derive(Debug, Clone, Default)]
pub struct OcadParamStringDictionary {
    /// Strings that occur once: types from 1024 (`singleValueStrings`).
    single_value_strings: HashMap<i32, OcadParamString>,
    /// Strings that occur many times, in order of first insertion of the type (`multiValueStrings`).
    multi_value_strings: Vec<(i32, Vec<OcadParamString>)>,
}

impl OcadParamStringDictionary {
    /// Creates an empty dictionary.
    pub fn new() -> OcadParamStringDictionary {
        OcadParamStringDictionary::default()
    }

    /// Sets the string of a single value type (`ReplaceSingleValueParamString`).
    pub fn replace_single_value_param_string(&mut self, param_string: OcadParamString) {
        self.single_value_strings.insert(param_string.st_type, param_string);
    }

    /// Replaces the list of strings of a multiple value type; the type is that of the first string
    /// (`ReplaceMultiValueParamStrings`).
    pub fn replace_multi_value_param_strings(&mut self, param_strings: Vec<OcadParamString>) {
        let Some(first) = param_strings.first() else { return };
        let st_type = first.st_type;
        match self.multi_value_strings.iter_mut().find(|(t, _)| *t == st_type) {
            Some(entry) => entry.1 = param_strings,
            None => self.multi_value_strings.push((st_type, param_strings)),
        }
    }

    /// Adds a string of a multiple value type (`AddMultiValueParamString`).
    pub fn add_multi_value_param_string(&mut self, param_string: OcadParamString) {
        let st_type = param_string.st_type;
        match self.multi_value_strings.iter_mut().find(|(t, _)| *t == st_type) {
            Some(entry) => entry.1.push(param_string),
            None => self.multi_value_strings.push((st_type, vec![param_string])),
        }
    }

    /// Adds a string, in the single or the multiple value collection by its type (`AddParamString`).
    pub fn add_param_string(&mut self, param_string: OcadParamString) {
        if param_string.st_type < ocad_string_param::FIRST_SINGLE_PARAM {
            self.add_multi_value_param_string(param_string);
        } else {
            self.replace_single_value_param_string(param_string);
        }
    }

    /// The string of a single value type, if any (`GetSingleValueParamString`).
    pub fn get_single_value_param_string(&self, st_type: i32) -> Option<&OcadParamString> {
        self.single_value_strings.get(&st_type)
    }

    /// The strings of a multiple value type; empty when there are none (`GetMultiValueParamString`).
    pub fn get_multi_value_param_string(&self, st_type: i32) -> &[OcadParamString] {
        self.multi_value_strings.iter().find(|(t, _)| *t == st_type).map_or(&[], |(_, v)| v.as_slice())
    }

    /// All the strings: the single value ones sorted by type, then the multiple value ones
    /// (`GetAllParamStrings`).
    pub fn get_all_param_strings(&self) -> Vec<&OcadParamString> {
        let mut keys: Vec<i32> = self.single_value_strings.keys().copied().collect();
        keys.sort_unstable();
        let mut result: Vec<&OcadParamString> = keys.iter().filter_map(|k| self.single_value_strings.get(k)).collect();
        for (_, list) in &self.multi_value_strings {
            result.extend(list.iter());
        }
        result
    }
}
