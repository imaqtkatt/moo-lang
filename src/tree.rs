pub mod ast {
    use crate::shared::Selector;

    #[derive(Clone, Debug)]
    pub enum Expression {
        Variable(String),
        Field(String),
        Constant(Constant),
        SelfRef,
        Err(Box<Expression>),
        Propagate(Box<Expression>),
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
        New(String, Vec<Type>, Vec<(String, Expression)>),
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
        Void,

        Named(String, Vec<Type>),
        Err(Box<Type>, Box<Type>),
        Nullable(Box<Type>),

        Hole,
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
        Err(Typed<Expression>),
        Propagate(Typed<Expression>),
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
        New(String, Vec<(String, Typed<Expression>)>),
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
        Err(Expression),

        If(Expression, Expression, Expression),
        IfNotNull(Expression, Expression, Expression),
        UnwrapErr(Expression),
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

    #[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Ref {
        Unit,
        Null,
        IntZero,
        IntOne,
        SelfRef,
        Phi {
            cons_blk: BlockId,
            altr_blk: BlockId,
        },
        Instruction(u32),
    }

    impl Ref {
        pub fn trivial(&self) -> bool {
            match self {
                Ref::Unit | Ref::Null | Ref::IntZero | Ref::IntOne | Ref::SelfRef => true,
                Ref::Phi { .. } | Ref::Instruction(_) => false,
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub enum Constant {
        Int(i32),
        String(u32),
    }

    #[derive(Clone, Debug)]
    pub enum Instruction {
        Constant {
            src: Constant,
        },
        Load {
            local: Local,
        },
        Store {
            local: Local,
            src: Ref,
        },
        IsNull {
            src: Ref,
        },
        FieldGet {
            recv: Ref,
            offset: u32,
        },
        FieldSet {
            recv: Ref,
            val: Ref,
            offset: u32,
        },
        InstanceCall {
            method: u32,
            recv: Ref,
            args: Vec<Ref>,
        },
        StaticCall {
            class: u32,
            method: u32,
            args: Vec<Ref>,
        },
        Alloc {
            class: u32,
            size: u32,
        },
    }

    #[derive(Clone)]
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
        JumpWith(BlockId, Ref),
        Branch(Ref, BlockId, BlockId),
        ReturnVoid,
        Return(Ref),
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

    impl std::fmt::Debug for Ref {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Unit => write!(f, "Unit"),
                Self::Null => write!(f, "Null"),
                Self::IntZero => write!(f, "IntZero"),
                Self::IntOne => write!(f, "IntOne"),
                Self::SelfRef => write!(f, "SelfRef"),
                Self::Phi {
                    cons_blk: a,
                    altr_blk: b,
                } => write!(f, "Phi({a:?}, {b:?})"),
                Self::Instruction(i) => write!(f, "%{i}"),
            }
        }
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

    impl std::fmt::Debug for Block {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            writeln!(f, "Block({:?})", self.id)?;
            for (i, instruction) in self.instructions.iter().enumerate() {
                writeln!(f, "%{} = {:?}", i, instruction)?;
            }
            writeln!(f, "{:?}", self.termination)
        }
    }
}

mod ir2 {
    use std::rc::Rc;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Local(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct ClassId(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct FieldId(pub u32);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct MethodId(pub u32);

    #[derive(Clone, Debug)]
    pub enum Stmt {
        Let(Local, Rc<Stmt>),
        If(Rc<Stmt>, Rc<Stmt>, Rc<Stmt>),
        Blk(Vec<Stmt>),
        Err(Rc<Stmt>),
        Propagate(Rc<Stmt>),
        New(ClassId, Vec<Stmt>),
        FieldGet(FieldId, Rc<Stmt>),
        FieldSet(Rc<Stmt>, FieldId, Rc<Stmt>),
        InstanceCall(Rc<Stmt>, MethodId, Vec<Stmt>),
        StaticCall(ClassId, MethodId, Vec<Stmt>),
        Expr(Expr),
    }

    #[derive(Clone, Debug)]
    pub enum Expr {
        Constant(Constant),
        Var(Local),
        SelfRef,
    }

    #[derive(Clone, Debug)]
    pub enum Constant {
        Null,
        Int(i32),
        Bool(bool),
        Str(String),
    }
}
