use std::{iter::Peekable, str::Chars};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenType {
    Ident,
    Number,
    String,
    True,
    False,
    Null,
    SelfRef,

    Keyword,
    Underscore,

    LParens,
    RParens,
    LBracket,
    RBracket,

    At,
    Comma,
    Semicolon,
    Ampersand,
    Equal,
    FatArrow,
    Or,
    And,

    QuestionMark,
    ExclamationMark,
    TypeInt,
    TypeBool,
    TypeStr,
    TypeVoid,

    Class,
    New,
    Err,
    If,
    Then,
    Else,
    Let,
    As,
    In,
    Def,

    Error,
    Eof,
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub token_type: TokenType,
    pub start: usize,
}

pub struct Lexer<'a> {
    index: usize,
    start: usize,

    source: &'a str,
    peekable: Peekable<Chars<'a>>,
}

// TODO: revise idents
fn is_ident(c: &char) -> bool {
    " \r\n\t()[]=>:;,&".find(*c).is_none()
}

#[allow(unused)]
fn is_ident_end(c: &char) -> bool {
    const IDENT_END: &'static str = "!?";
    todo!()
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            index: 0,
            start: 0,
            source,
            peekable: source.chars().peekable(),
        }
    }

    pub fn source(&self) -> &str {
        self.source
    }

    fn next_char(&mut self) -> Option<char> {
        let c = self.peekable.next()?;
        self.index += c.len_utf8();
        Some(c)
    }

    fn save(&mut self) {
        self.start = self.index;
    }

    fn consume(&mut self, c: char) -> bool {
        if let Some(d) = self.peekable.peek().copied() {
            if c == d {
                _ = self.next_char().unwrap();
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    fn skip_while(&mut self, predicate: impl Fn(&char) -> bool) {
        while let Some(c) = self.peekable.peek() {
            if predicate(c) {
                _ = self.next_char().unwrap();
            } else {
                break;
            }
        }
    }

    fn skip_whitespaces(&mut self) {
        self.skip_while(char::is_ascii_whitespace);
    }

    fn skip_comments(&mut self) {
        if self.consume('-') && self.consume('-') {
            self.skip_while(|c| *c != '\n');
        }
    }

    fn skip(&mut self) {
        while let Some(c) = self.peekable.peek() {
            match c {
                c if c.is_ascii_whitespace() => self.skip_whitespaces(),
                '-' => {
                    let mut it = self.peekable.clone();
                    it.next();

                    if let Some('-') = it.peek() {
                        self.skip_comments();
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
    }

    const fn token(&self, token_type: TokenType) -> Token {
        Token {
            token_type,
            start: self.start,
        }
    }

    const fn keyword(&self) -> Token {
        Token {
            token_type: TokenType::Keyword,
            start: self.start,
        }
    }

    fn string(&mut self) -> Token {
        self.save();
        let mut buf = String::with_capacity(16);

        loop {
            match self.peekable.peek() {
                Some('\'') => break,
                Some(_) => buf.push(self.next_char().unwrap()),
                None => return self.token(TokenType::Error),
            }
        }

        self.consume('\'');

        Token {
            token_type: TokenType::String,
            start: self.start,
        }
    }

    pub fn next_token(&mut self) -> Token {
        self.skip();
        self.save();

        let next_char = self.next_char();

        if next_char.is_none() {
            return self.token(TokenType::Eof);
        }

        let token_type = match next_char.unwrap() {
            '(' => TokenType::LParens,
            ')' => TokenType::RParens,
            '[' => TokenType::LBracket,
            ']' => TokenType::RBracket,
            '@' => TokenType::At,
            ',' => TokenType::Comma,
            ';' => TokenType::Semicolon,
            '&' => TokenType::Ampersand,
            '?' => TokenType::QuestionMark,
            '!' => TokenType::ExclamationMark,
            '\'' => return self.string(),
            '=' if self.consume('>') => TokenType::FatArrow,
            '=' => TokenType::Equal,
            '-' => todo!(),
            '_' => TokenType::Underscore,
            c if c.is_ascii_digit() => {
                self.skip_while(char::is_ascii_digit);
                TokenType::Number
            }
            c if c.is_ascii_alphanumeric() => {
                self.skip_while(is_ident);
                let lexeme = String::from(&self.source[self.start..self.index]);
                if self.consume(':') {
                    return self.keyword();
                } else {
                    self.ident(lexeme)
                }
            }
            _ => TokenType::Error,
        };

        self.token(token_type)
    }

    fn ident(&self, lexeme: String) -> TokenType {
        match lexeme.as_str() {
            "let" => TokenType::Let,
            "in" => TokenType::In,
            "def" => TokenType::Def,
            "class" => TokenType::Class,
            "new" => TokenType::New,
            "err" => TokenType::Err,
            "if" => TokenType::If,
            "as" => TokenType::As,
            "then" => TokenType::Then,
            "else" => TokenType::Else,
            "or" => TokenType::Or,
            "and" => TokenType::And,
            "true" => TokenType::True,
            "false" => TokenType::False,
            "null" => TokenType::Null,
            "self" => TokenType::SelfRef,
            "int" => TokenType::TypeInt,
            "bool" => TokenType::TypeBool,
            "str" => TokenType::TypeStr,
            "void" => TokenType::TypeVoid,
            _ => TokenType::Ident,
        }
    }
}

impl Token {
    pub fn token_end(&self, source: &str) -> usize {
        match self.token_type {
            TokenType::LParens
            | TokenType::RParens
            | TokenType::LBracket
            | TokenType::RBracket
            | TokenType::At
            | TokenType::Comma
            | TokenType::Semicolon
            | TokenType::Ampersand
            | TokenType::Equal
            | TokenType::QuestionMark
            | TokenType::ExclamationMark
            | TokenType::Underscore => self.start + 1,

            TokenType::FatArrow | TokenType::If | TokenType::As | TokenType::In | TokenType::Or => {
                self.start + 2
            }

            TokenType::Let
            | TokenType::Def
            | TokenType::TypeInt
            | TokenType::TypeStr
            | TokenType::New
            | TokenType::Err
            | TokenType::And => self.start + 3,

            TokenType::Then
            | TokenType::Else
            | TokenType::True
            | TokenType::SelfRef
            | TokenType::TypeBool
            | TokenType::TypeVoid
            | TokenType::Null => self.start + 4,

            TokenType::False | TokenType::Class => self.start + 5,

            TokenType::Keyword => {
                // Skip ':'
                let idx = &source[self.start..].find(':').unwrap();
                self.start + idx
            }
            TokenType::Ident => {
                let idx = &source[self.start..].find(|c: char| !is_ident(&c)).unwrap();
                self.start + idx
            }
            TokenType::Number => {
                let idx = &source[self.start..]
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap();
                self.start + idx
            }
            TokenType::String => {
                let idx = &source[self.start..].find('\'').unwrap();
                self.start + idx
            }
            TokenType::Error => {
                if let Some(idx) = &source[self.start..].find(' ') {
                    self.start + idx
                } else {
                    self.start + 1
                }
            }

            TokenType::Eof => self.start,
        }
    }

    pub fn lexeme<'a>(&self, source: &'a str) -> &'a str {
        let end = self.token_end(source);
        &source[self.start..end]
    }

    #[allow(unused)]
    pub fn line_col(&self, source: &str) -> (usize, usize) {
        todo!()
    }
}

impl<'a> Lexer<'a> {
    pub fn lexeme(&self, token: Token) -> &'a str {
        token.lexeme(self.source)
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.source.len() {
            None
        } else {
            Some(self.next_token())
        }
    }
}

#[cfg(test)]
mod test {
    use crate::lexer::Lexer;

    #[test]
    fn test_lexer() {
        let source = r#"
            class Person name: str

            let Person set-name: str => void
            def Person set-name: new-name => name = new-name
        "#;

        let mut lexer = Lexer::new(source);
        while let Some(token) = lexer.next() {
            println!("{token:?}");
        }
    }
}
