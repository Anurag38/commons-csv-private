pub struct ExtendedBufferedReader {
    pub(crate) input: Vec<char>,
    pub(crate) pos: usize,
    pub(crate) last_char: Option<char>,
    pub(crate) line_number: i64,
}

pub fn new(input: &str) -> ExtendedBufferedReader {
    ExtendedBufferedReader {
        input: input.chars().collect(),
        pos: 0,
        last_char: None,
        line_number: 1,
    }
}

impl ExtendedBufferedReader {
    pub fn read(&mut self) -> Option<char> {
        todo!()
    }

    pub fn peek(&self) -> Option<char> {
        todo!()
    }

    pub fn look_ahead(&self) -> Option<char> {
        todo!()
    }

    pub fn get_last_char(&self) -> Option<char> {
        todo!()
    }

    pub fn read_line(&mut self) -> Option<String> {
        todo!()
    }

    pub fn get_line_number(&self) -> i64 {
        todo!()
    }

    pub fn get_position(&self) -> i64 {
        todo!()
    }
}
