pub mod ast {
    use crate::shared::Selector;

    #[derive(Clone, Debug)]
    pub enum Expression {
        Variable(String),
        Field(String),
        Constant(Constant),
        SelfRef,
        IfThenElse(Box<Expression>, Box<Expression>, Box<Expression>),
        IfLetThenElse(
            Box<Expression>,
            Option<String>,
            Box<Expression>,
            Box<Expression>,
        ),
        Seq(Box<Expression>, Box<Expression>),
        Cascade(Box<Expression>, Vec<(CallType, Vec<Expression>)>),
        Pipe(Box<Expression>, Vec<(CallType, Vec<Expression>)>),
        Assignment(Box<Expression>, Box<Expression>),
        Call(Box<Expression>, CallType, Vec<Expression>),
        Instantiate(String, Vec<Type>, Vec<(String, Expression)>),
        Group(Box<Expression>),
    }

    #[derive(Clone, Debug)]
    pub enum CallType {
        Unary(Selector),
        Keyword(Selector),
    }

    impl CallType {
        pub fn selector(self) -> Selector {
            match self {
                CallType::Unary(selector) => selector,
                CallType::Keyword(selector) => selector,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub enum Constant {
        Null,
        Integer(i32),
        Boolean(bool),
        String(String),
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum Type {
        Int,
        Bool,
        Str,

        Named(String, Vec<Type>),
        Nullable(Box<Type>),
    }

    #[derive(Clone, Debug)]
    pub struct ClassDefinition {
        pub class_name: String,
        pub generics: Vec<String>,
        pub fields: Vec<(String, Type)>,
    }

    #[derive(Clone, Debug)]
    pub struct MethodDeclaration {
        pub method_type: MethodType,
        pub receiver: String,
        pub selector: Selector,
        pub parameters: Vec<Type>,
        pub body: Option<Type>,
    }

    #[derive(Clone, Debug)]
    pub struct MethodDefinition {
        pub method_type: MethodType,
        pub receiver: String,
        pub selector: Selector,
        pub parameters: Vec<String>,
        pub body: Expression,
    }

    #[derive(Clone, Debug)]
    pub enum MethodType {
        Class,
        Instance,
    }

    #[derive(Clone, Debug)]
    pub enum TopLevel {
        ClassDefinition(ClassDefinition),
        MethodDeclaration(MethodDeclaration),
        MethodDefinition(MethodDefinition),
    }

    #[derive(Clone, Debug)]
    pub struct Program(pub Vec<TopLevel>);
}

pub mod typed {
    use crate::shared::Selector;

    #[derive(Clone, Debug)]
    pub enum Expression {
        Variable(String),
        Constant(Constant),
        SelfRef,
        Let(String, Typed<Expression>),
        IfThenElse(Typed<Expression>, Typed<Expression>, Typed<Expression>),
        IfLetThenElse(
            Typed<Expression>,
            Option<String>,
            Typed<Expression>,
            Typed<Expression>,
        ),
        Seq(Typed<Expression>, Typed<Expression>),
        Cascade(Typed<Expression>, Vec<(Selector, Vec<Typed<Expression>>)>),
        Pipe(Typed<Expression>, Vec<(Selector, Vec<Typed<Expression>>)>),
        Load(String),
        Store(String, Typed<Expression>),
        InstanceCall(Typed<Expression>, Selector, Vec<Typed<Expression>>),
        ClassCall(String, Selector, Vec<Typed<Expression>>),
        Instantiate(String, Vec<(String, Typed<Expression>)>),
    }

    #[derive(Clone, Debug)]
    pub enum Constant {
        Null,
        Integer(i32),
        Boolean(bool),
        String(String),
    }

    #[derive(Clone, Debug)]
    pub struct Typed<A: Clone> {
        pub value: Box<A>,
        pub r#type: crate::sema::TypeId,
    }

    impl<A: Clone> Typed<A> {
        pub fn new(value: A, r#type: crate::sema::TypeId) -> Self {
            Self {
                value: Box::new(value),
                r#type,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct ClassDefinition {
        pub class_type: crate::sema::ClassType,
        pub class_name: String,
        pub fields: Vec<(String, crate::sema::TypeId)>,
    }

    #[derive(Clone, Debug)]
    pub struct MethodDefinition {
        pub method_type: MethodType,
        pub receiver: String,
        pub selector: Selector,
        pub parameters: Vec<String>,
        pub parameter_types: Vec<crate::sema::TypeId>,
        pub return_type: crate::sema::TypeId,
        pub body: Typed<Expression>,
    }

    #[derive(Clone, Copy, Debug)]
    pub enum MethodType {
        Class,
        Instance,
    }

    pub enum TopLevel {
        ClassDefinition(ClassDefinition),
        MethodDefinition(MethodDefinition),
    }

    pub struct Program(pub Vec<TopLevel>);

    impl From<crate::tree::ast::MethodType> for MethodType {
        fn from(value: crate::tree::ast::MethodType) -> Self {
            match value {
                super::ast::MethodType::Class => Self::Class,
                super::ast::MethodType::Instance => Self::Instance,
            }
        }
    }
}

pub mod ir {
    use std::rc::Rc;

    use crate::{sema, shared::Selector};

    #[derive(Clone, Debug)]
    pub enum Expr {
        Variable(Local),
        Constant(Constant),
        SelfRef,

        Let(Local, Expression),

        If(Expression, Expression, Expression),
        IfNotNull(Expression, Expression, Expression),
        Seq(Expression, Expression),

        FieldGet(Expression, FieldId, u32),
        FieldSet(Expression, FieldId, u32, Expression),

        InstanceCall(Expression, MethodId, Vec<Expression>),
        ClassCall(ClassId, MethodId, Vec<Expression>),

        Instantiate(ClassId, Vec<Expression>),
    }

    pub type Expression = Rc<Expr>;

    #[derive(Clone, Debug)]
    pub enum Constant {
        Null,
        Int(i32),
        Bool(bool),
        Str(String),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Local(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct FieldId(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct MethodId(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct ClassId(pub u32);

    #[derive(Clone, Debug)]
    pub struct Program {
        pub classes: Vec<Class>,
        pub methods: Vec<Method>,
        pub fields: Vec<Field>,

        pub entrypoint: Option<MethodId>,
    }

    impl Program {
        pub fn new(classes: Vec<Class>, methods: Vec<Method>, fields: Vec<Field>) -> Self {
            Self {
                classes,
                methods,
                fields,
                entrypoint: None,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MethodType {
        Class,
        Instance,
    }

    impl From<crate::tree::typed::MethodType> for MethodType {
        fn from(value: crate::tree::typed::MethodType) -> Self {
            match value {
                super::typed::MethodType::Class => Self::Class,
                super::typed::MethodType::Instance => Self::Instance,
            }
        }
    }

    #[derive(Clone, Debug)]
    pub struct Class {
        pub id: ClassId,
        pub name: String,
        pub fields: Vec<FieldId>,
        pub methods: Vec<MethodId>,
    }

    #[derive(Clone, Debug)]
    pub struct Field {
        pub id: FieldId,
        pub offset: u32,
        pub name: String,
        pub ty: sema::TypeId,
    }

    #[derive(Clone, Debug)]
    pub struct Method {
        pub id: MethodId,
        pub receiver: ClassId,
        pub selector: Selector,
        pub method_type: MethodType,
        pub parameters: Vec<sema::TypeId>,
        pub return_type: sema::TypeId,
        pub locals: usize,
        pub body: Expression,
    }
}

pub mod bb {
    use crate::{sema, shared::Selector};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct Local(pub u32);

    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Value {
        Unit,
        Phi(Box<Value>, Box<Value>),
        Ref(u32),
    }

    #[derive(Clone, Copy, Debug)]
    pub enum Constant {
        Null,
        Int(i32),
        String(u32),
        SelfRef,
    }

    #[derive(Clone, Debug)]
    pub enum Instruction {
        Constant {
            dst: Value,
            src: Constant,
        },
        Load {
            dst: Value,
            local: Local,
        },
        Store {
            local: Local,
            src: Value,
        },
        IsNull {
            dst: Value,
            src: Value,
        },
        FieldGet {
            dst: Value,
            recv: Value,
            offset: u32,
        },
        FieldSet {
            recv: Value,
            val: Value,
            offset: u32,
        },
        InstanceCall {
            dst: Value,
            method: u32,
            recv: Value,
            args: Vec<Value>,
        },
        StaticCall {
            dst: Value,
            class: u32,
            method: u32,
            args: Vec<Value>,
        },
        Instantiate {
            dst: Value,
            class: u32,
            args: Vec<Value>,
        },
    }

    #[derive(Clone, Debug)]
    pub struct Block {
        pub id: BlockId,
        pub instructions: Vec<Instruction>,
        pub termination: Termination,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct BlockId(pub usize);

    impl Block {
        pub fn new(block_id: BlockId) -> Self {
            Self {
                id: block_id,
                instructions: Vec::new(),
                termination: Termination::ReturnVoid,
            }
        }

        pub fn push(&mut self, instruction: Instruction) {
            self.instructions.push(instruction);
        }

        pub fn terminate(&mut self, termination: Termination) {
            self.termination = termination;
        }
    }

    #[derive(Clone, Debug)]
    pub enum Termination {
        Jump(BlockId),
        Branch(Value, BlockId, BlockId),
        ReturnVoid,
        Return(Value),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct MethodId(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct ClassId(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum MethodType {
        Class,
        Instance,
    }

    pub struct Method {
        pub id: MethodId,
        pub receiver: ClassId,
        pub selector: Selector,
        pub method_type: MethodType,
        pub parameters: Vec<sema::TypeId>,
        pub return_type: sema::TypeId,
        pub locals: usize,
        pub main_block: BlockId,
        pub blocks: Vec<Block>,
    }

    impl std::fmt::Debug for Method {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            writeln!(f, "main_block = {:?}", self.main_block)?;
            for block in self.blocks.iter() {
                writeln!(f, "{block:?}")?;
            }
            writeln!(f)
        }
    }
}
