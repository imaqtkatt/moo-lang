use std::collections::BTreeMap;

use crate::{
    shared::Selector,
    tree::{self},
};

#[derive(Debug)]
pub struct Context {
    pub classes: BTreeMap<String, Class>,

    pub instance_methods: BTreeMap<(ClassType, Selector), Method>,
    pub class_methods: BTreeMap<(ClassType, Selector), Method>,

    pub class_instantiations: BTreeMap<(ClassType, Vec<TypeId>), ClassInstance>,

    // pub method_instantiations: BTreeMap<(ClassType, Selector)>,
    locals: BTreeMap<String, (Bind, TypeId)>,

    type_variables: BTreeMap<String, TypeId>,

    pub type_context: TypeContext,
    expected_error: Option<TypeId>,
    expected_nullable: Option<TypeId>,
    // substitutions: BTreeMap<TypeVar, Type>,
}

#[allow(unused)]
#[derive(Clone, Debug)]
pub enum AnalysisError {
    UnboundVariable(String),
    UnboundInstanceMethod(Selector),
    UnboundClassMethod(Selector),
    UnboundClass(String),
    MissingDeclaration(Selector),
    ExpectedClass,
    ExpectedNullable { got: Type },
    AssignmentToVoid,
    ExpectedVariable,
    ExpectedFieldVariable,
    ExpectedLValue,
    ExpectedRValue,
    ConstructorInitError,
    FieldInitError { missing: String },
    TypeError { got: Type, expected: Type },
    CannotPropagate,
}

impl std::fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnalysisError::UnboundVariable(name) => write!(f, "Unbound Variable: {name}"),
            AnalysisError::UnboundInstanceMethod(selector) => {
                write!(f, "Unbound instance method: {selector}")
            }
            AnalysisError::UnboundClassMethod(selector) => {
                write!(f, "Unbound class method: {selector}")
            }
            AnalysisError::UnboundClass(name) => {
                write!(f, "Unbound class: {name}")
            }
            AnalysisError::MissingDeclaration(selector) => {
                write!(f, "Missing declaration: {selector}")
            }
            AnalysisError::ExpectedClass => write!(f, "Expected Class"),
            AnalysisError::ExpectedNullable { got } => {
                write!(f, "Expected a nullable type but got: {:?}", got)
            }
            AnalysisError::AssignmentToVoid => write!(f, "Assignment to a void value"),
            AnalysisError::ExpectedVariable => write!(f, "Expected a variable"),
            AnalysisError::ExpectedFieldVariable => write!(f, "Expected a field variable"),
            AnalysisError::ExpectedLValue => write!(f, "Expected a left value"),
            AnalysisError::ExpectedRValue => write!(f, "Expected a right value"),
            AnalysisError::ConstructorInitError => write!(f, "Constructor initialization error"),
            AnalysisError::FieldInitError { missing } => {
                write!(f, "Field initialization error, missing '{missing}'")
            }
            AnalysisError::TypeError { got, expected } => {
                write!(f, "Type error - expected: {:?}, got: {:?}", expected, got)
            }
            AnalysisError::CannotPropagate => write!(f, "Cannot propagate error type"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Method {
    param_types: Vec<TypeId>,
    return_type: TypeId,
}

#[derive(Clone, Debug)]
pub struct Class {
    pub class_type: ClassType,
    pub generics: Vec<String>,
    type_vars: Vec<TypeId>,
    pub fields: Vec<(String, TypeId)>,
}

impl Class {
    fn non_defined(class_type: ClassType, generics: &[String]) -> Self {
        Self {
            class_type,
            generics: Vec::from(generics),
            type_vars: Vec::new(),
            fields: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClassInstance {
    class_type: ClassType,
    pub type_id: TypeId,
    generics: Vec<TypeId>,
    pub fields: Vec<(String, TypeId)>,
}

#[derive(Clone, Copy, Debug)]
enum Bind {
    Field,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TypeId(u32);

#[derive(Clone, Copy, Debug, Hash)]
pub struct HoleId(u32);

impl PartialEq for HoleId {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for HoleId {}

#[derive(Debug, Default)]
pub struct TypeContext {
    types: Vec<Type>,
    type_cache: std::collections::HashMap<Type, TypeId>,
    holes: Vec<Hole>,
}

#[derive(Clone, Debug)]
pub struct Hole(std::rc::Rc<std::cell::RefCell<Option<TypeId>>>);

const NULL_TYPE: TypeId = TypeId(0);
pub const VOID_TYPE: TypeId = TypeId(1);
const INT_TYPE: TypeId = TypeId(2);
const BOOL_TYPE: TypeId = TypeId(3);
const STR_TYPE: TypeId = TypeId(4);
#[allow(unused)]
const NEVER_TYPE: TypeId = TypeId(5);

const CONST_TYPES: &[Type] = &[
    Type::Null,
    Type::Void,
    Type::Int,
    Type::Bool,
    Type::Str,
    Type::Never,
];

impl TypeId {
    pub const fn is_void(self) -> bool {
        self.0 == VOID_TYPE.0
    }

    pub const fn new(idx: u32) -> Self {
        Self(6 + idx)
    }

    pub const fn index(self) -> Option<usize> {
        if self.0 > 5 {
            Some((self.0 - 6) as usize)
        } else {
            None
        }
    }
}

impl TypeContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&mut self, t: Type) -> TypeId {
        if let Type::TypeVar(..) = t {
            let id = self.types.len() as u32;
            let type_id = TypeId::new(id);
            self.types.push(t);
            return type_id;
        }

        let entry = self.type_cache.entry(t.clone());
        match entry {
            std::collections::hash_map::Entry::Vacant(vacant) => {
                let id = self.types.len() as u32;
                let type_id = TypeId::new(id);
                self.types.push(t);
                *vacant.insert(type_id)
            }
            std::collections::hash_map::Entry::Occupied(occupied) => *occupied.get(),
        }
    }

    pub fn get(&self, type_id: TypeId) -> &Type {
        if let Some(idx) = type_id.index() {
            &self.types[idx]
        } else {
            &CONST_TYPES[type_id.0 as usize]
        }
    }

    pub fn new_hole(&mut self) -> TypeId {
        let hole_id = HoleId(self.holes.len() as u32);
        self.holes
            .push(Hole(std::rc::Rc::new(std::cell::RefCell::new(None))));
        self.put(Type::Hole(hole_id))
    }

    pub fn get_hole(&self, HoleId(id): HoleId) -> Hole {
        self.holes[id as usize].clone()
    }

    pub fn unify_hole(&self, HoleId(id): HoleId, t_id: TypeId) -> bool {
        let hole = &self.holes[id as usize];
        let mut hole_mut = hole.0.borrow_mut();
        match &*hole_mut {
            Some(a_id) => {
                let a = self.get(*a_id);
                let t = self.get(t_id);
                Type::unify(self, a, t, *a_id, t_id)
            }
            None => {
                hole_mut.replace(t_id);
                true
            }
        }
    }

    pub fn force(&self, t: TypeId) -> TypeId {
        let mut t_id = t;
        loop {
            match self.get(t_id) {
                Type::Hole(hole_id) => {
                    let hole = self.get_hole(*hole_id);
                    match &*hole.0.borrow() {
                        Some(link) => t_id = *link,
                        None => break t_id,
                    }
                }
                _ => break t_id,
            }
        }
    }
}

// TODO: implement pretty print for Type
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Void,
    Int,
    Bool,
    Str,
    Never,
    Err(TypeId, TypeId),
    Class(ClassType, Vec<TypeId>),
    // ClassInstantiated(ClassType, Vec<TypeId>),
    Nullable(TypeId),
    TypeVar(TypeVar),
    Hole(HoleId),
    Null,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClassType(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TypeVar(u32);

impl Type {
    fn unify(type_context: &TypeContext, a: &Type, b: &Type, a_id: TypeId, b_id: TypeId) -> bool {
        match (a, b) {
            (Type::Never, _) | (_, Type::Never) => true,

            (Type::Void, Type::Void) => true,
            (Type::Int, Type::Int) => true,
            (Type::Bool, Type::Bool) => true,
            (Type::Str, Type::Str) => true,

            (Type::TypeVar(a), Type::TypeVar(b)) => a == b,

            (Type::Class(a, b), Type::Class(c, d)) if a == c => {
                b.iter().zip(d.iter()).all(|(x_id, y_id)| {
                    let x = type_context.get(*x_id);
                    let y = type_context.get(*y_id);
                    Type::unify(type_context, x, y, *x_id, *y_id)
                })
            }

            (Type::Null, Type::Nullable(_)) => true,
            (Type::Nullable(a_id), Type::Nullable(b_id)) => {
                let a = type_context.get(*a_id);
                let b = type_context.get(*b_id);
                Type::unify(type_context, a, b, *a_id, *b_id)
            }
            (a, Type::Nullable(b_id)) => {
                let b = type_context.get(*b_id);
                Type::unify(type_context, a, b, a_id, *b_id)
            }

            (Type::Hole(a), Type::Hole(b)) if a == b => true,
            (Type::Hole(a), _b) => type_context.unify_hole(*a, b_id),
            (_a, Type::Hole(b)) => type_context.unify_hole(*b, a_id),

            (Type::Err(a, b), Type::Err(c, d)) => {
                let a_ = type_context.get(*a);
                let c_ = type_context.get(*c);
                if !Type::unify(type_context, a_, c_, *a, *c) {
                    return false;
                }
                let b_ = type_context.get(*b);
                let d_ = type_context.get(*d);
                Type::unify(type_context, b_, d_, *b, *d)
            }
            (a, Type::Err(b_id, _)) => {
                let b = type_context.get(*b_id);
                Type::unify(type_context, a, b, a_id, *b_id)
            }

            (_, _) => false,
        }
    }
}

pub trait Analyze {
    type Output;

    fn analyze(self, ctx: &mut Context) -> Result<Self::Output, AnalysisError>;
}

impl Context {
    fn scope<T>(
        &mut self,
        name: &str,
        value: (Bind, TypeId),
        scope: impl FnOnce(&mut Context) -> T,
    ) -> T {
        self.bind(name, value);
        let result = scope(self);
        _ = self.locals.remove(name);
        result
    }

    fn lookup_local(&self, name: &str) -> Result<(Bind, TypeId), AnalysisError> {
        self.locals
            .get(name)
            .cloned()
            .ok_or(AnalysisError::UnboundVariable(String::from(name)))
    }

    fn bind(&mut self, name: &str, value: (Bind, TypeId)) -> Option<(Bind, TypeId)> {
        self.locals.insert(String::from(name), value)
    }

    fn lookup_class(&self, class_name: &str) -> Result<Class, AnalysisError> {
        self.classes.get(class_name).cloned().ok_or(
            AnalysisError::UnboundClass(String::from(class_name)), // panic!("unbound {class_name}")
        )
    }

    fn lookup_instance_method(
        &self,
        class_type: ClassType,
        selector: Selector,
    ) -> Result<Method, AnalysisError> {
        self.instance_methods
            .get(&(class_type, selector.clone()))
            .cloned()
            .ok_or(AnalysisError::UnboundInstanceMethod(selector))
    }

    fn lookup_class_method(
        &self,
        class_type: ClassType,
        selector: Selector,
    ) -> Result<Method, AnalysisError> {
        self.class_methods
            .get(&(class_type, selector.clone()))
            .cloned()
            .ok_or(AnalysisError::UnboundClassMethod(selector))
    }

    fn bind_type_variable(&mut self, name: &str, t: TypeId) {
        self.type_variables.insert(String::from(name), t);
    }

    fn lookup_type_variable(&self, name: &str) -> Result<TypeId, AnalysisError> {
        self.type_variables
            .get(name)
            .cloned()
            .ok_or(AnalysisError::UnboundVariable(String::from(name)))
    }

    fn instantiate_class(
        &mut self,
        class_name: &str,
        args: Vec<TypeId>,
    ) -> Result<ClassInstance, AnalysisError> {
        let class = self.lookup_class(class_name)?;

        assert_eq!(class.generics.len(), args.len());

        if let Some(class_instance) = self
            .class_instantiations
            .get(&(class.class_type, args.clone()))
        {
            // println!("{class_instance:?}...");
            return Ok(class_instance.clone());
        }

        // println!("instantiating class with args = {args:?}");

        let instantiated_fields = class
            .fields
            .iter()
            .map(|(name, t)| (name.clone(), self.instantiate(*t, &args)))
            .collect::<Vec<_>>();

        // println!("class fields = {:?}", class.fields);
        println!("instantiated_fields = {instantiated_fields:?}");

        let type_id = self
            .type_context
            .put(Type::Class(class.class_type, args.clone()));

        let class_instance = ClassInstance {
            class_type: class.class_type,
            type_id,
            generics: args.clone(),
            fields: instantiated_fields,
        };

        self.class_instantiations
            .insert((class.class_type, args), class_instance.clone());

        Ok(class_instance)
    }

    fn instantiate(&mut self, a: TypeId, args: &[TypeId]) -> TypeId {
        match self.type_context.get(a).clone() {
            Type::TypeVar(TypeVar(id)) => args[id as usize],
            Type::Class(class_type, generics) => {
                let new_generics = generics
                    .into_iter()
                    .map(|g| self.instantiate(g, args))
                    .collect::<Vec<TypeId>>();

                if let Some(instantiated) = self
                    .class_instantiations
                    .get(&(class_type, new_generics.clone()))
                {
                    instantiated.type_id
                } else {
                    self.type_context.put(Type::Class(class_type, new_generics))
                }
            }
            Type::Nullable(nullable) => {
                let new_nullable = self.instantiate(nullable, args);
                self.type_context.put(Type::Nullable(new_nullable))
            }
            Type::Hole(hole) => {
                let hole = self.type_context.get_hole(hole);
                let hole_ref = hole.0.borrow();
                match &*hole_ref {
                    Some(inner) => self.instantiate(*inner, args),
                    None => a,
                }
            }
            Type::Err(s, e) => {
                let s = self.instantiate(s, args);
                let e = self.instantiate(e, args);
                self.type_context.put(Type::Err(s, e))
            }
            Type::Void | Type::Int | Type::Bool | Type::Str | Type::Never | Type::Null => a,
        }
    }

    fn check_type(&self, a: TypeId, b: TypeId) -> Result<(), AnalysisError> {
        if a == b {
            Ok(())?
        }

        // if a == NEVER_TYPE {
        //     Ok(())?
        // }

        let a = self.type_context.force(a);
        let b = self.type_context.force(b);
        let a_ = self.type_context.get(a);
        let b_ = self.type_context.get(b);

        if Type::unify(&self.type_context, a_, b_, a, b) {
            Ok(())
        } else {
            Err(AnalysisError::TypeError {
                got: a_.clone(),
                expected: b_.clone(),
            })
        }
    }
}

// impl Type {
//     fn occurs(&self, type_var: TypeVar) -> bool {
//         match self {
//             Type::TypeVar(tv) => *tv == type_var,
//             Type::Void | Type::Int | Type::Bool | Type::Str | Type::Null => false,
//             Type::Class(_, items) => items.iter().any(|i| i.occurs(type_var)),
//             Type::Nullable(nullable) => nullable.occurs(type_var),
//         }
//     }
// }

fn check_expression(
    ctx: &mut Context,
    e: tree::ast::Expression,
    expected: TypeId,
) -> Result<tree::typed::Typed<tree::typed::Expression>, AnalysisError> {
    let synthesis = e.analyze(ctx)?;
    ctx.check_type(synthesis.r#type, expected)?;
    Ok(synthesis)
}

fn infer_constant(
    constant: tree::ast::Constant,
) -> Result<tree::typed::Typed<tree::typed::Expression>, AnalysisError> {
    let (constant, r#type) = match constant {
        tree::ast::Constant::Null => (tree::typed::Constant::Null, NULL_TYPE),
        tree::ast::Constant::Integer(i) => (tree::typed::Constant::Integer(i), INT_TYPE),
        tree::ast::Constant::Boolean(b) => (tree::typed::Constant::Boolean(b), BOOL_TYPE),
        tree::ast::Constant::String(s) => (tree::typed::Constant::String(s), STR_TYPE),
    };

    let constant = tree::typed::Expression::Constant(constant);

    Ok(tree::typed::Typed::new(constant, r#type))
}

impl Analyze for tree::ast::Expression {
    type Output = tree::typed::Typed<tree::typed::Expression>;

    fn analyze(self, ctx: &mut Context) -> Result<Self::Output, AnalysisError> {
        match self {
            tree::ast::Expression::Variable(name) => {
                let Ok((Bind::Local, t)) = ctx.lookup_local(&name) else {
                    Err(AnalysisError::UnboundVariable(name))?
                };
                let elaborated = tree::typed::Expression::Variable(name);
                Ok(Self::Output::new(elaborated, t))
            }
            tree::ast::Expression::Field(name) => {
                let Ok((Bind::Field, t)) = ctx.lookup_local(&format!("@{name}")) else {
                    Err(AnalysisError::ExpectedFieldVariable)?
                };
                let elaborated = tree::typed::Expression::Load(name);
                Ok(Self::Output::new(elaborated, t))
            }
            tree::ast::Expression::Constant(constant) => infer_constant(constant),
            tree::ast::Expression::SelfRef => Ok(Self::Output::new(
                tree::typed::Expression::SelfRef,
                ctx.locals["self"].1,
            )),
            tree::ast::Expression::Err(err) => {
                let err = err.analyze(ctx)?;
                let success_hole = ctx.type_context.new_hole();
                let t = ctx.type_context.put(Type::Err(success_hole, err.r#type));

                Ok(Self::Output::new(tree::typed::Expression::Err(err), t))
            }
            tree::ast::Expression::Propagate(e) => {
                enum PropagationType {
                    Err(TypeId),
                    Nullable(TypeId),
                }

                let propagation = match () {
                    _ if let Some(err) = ctx.expected_error => PropagationType::Err(err),
                    _ if let Some(null) = ctx.expected_nullable => PropagationType::Nullable(null),
                    _ => Err(AnalysisError::CannotPropagate)?,
                };

                match propagation {
                    PropagationType::Err(err_type) => {
                        let success_hole = ctx.type_context.new_hole();
                        let expected = ctx.type_context.put(Type::Err(success_hole, err_type));
                        let e = check_expression(ctx, *e, expected)?;
                        Ok(Self::Output::new(
                            tree::typed::Expression::PropagateErr(e),
                            success_hole,
                        ))
                    }
                    PropagationType::Nullable(inner) => {
                        let expected = ctx.type_context.put(Type::Nullable(inner));
                        let e = check_expression(ctx, *e, expected)?;
                        Ok(Self::Output::new(
                            tree::typed::Expression::PropagateNullable(e),
                            inner,
                        ))
                    }
                }
            }
            tree::ast::Expression::IfThenElse(condition, consequence, alternative) => {
                let condition = check_expression(ctx, *condition, BOOL_TYPE)?;

                let branch_type = ctx.type_context.new_hole();
                let consequence = check_expression(ctx, *consequence, branch_type)?;
                let alternative = check_expression(ctx, *alternative, branch_type)?;

                let if_then_else =
                    tree::typed::Expression::IfThenElse(condition, consequence, alternative);

                Ok(Self::Output::new(if_then_else, branch_type))
            }
            tree::ast::Expression::IfLetThenElse(nullable, refined, consequence, alternative) => {
                if let tree::ast::Expression::Variable(name) = *nullable {
                    let (bind, t) = ctx.lookup_local(&name)?;
                    let inner = nullable_type(ctx.type_context.get(t))?;

                    if refined.is_some() {
                        todo!("alias on variable")
                    }

                    let branch_type = ctx.type_context.new_hole();

                    let consequence = ctx.scope(&name, (bind, inner), |ctx| {
                        check_expression(ctx, *consequence, branch_type)
                    })?;

                    let alternative = ctx.scope(&name, (bind, NULL_TYPE), |ctx| {
                        check_expression(ctx, *alternative, branch_type)
                    })?;

                    // ctx.check_type(consequence.r#type, alternative.r#type)?;
                    // let branch_type = consequence.r#type;

                    let nullable = match bind {
                        Bind::Field => tree::typed::Expression::Load(name.clone()),
                        Bind::Local => tree::typed::Expression::Variable(name.clone()),
                    };
                    let nullable = tree::typed::Typed::new(nullable, t);

                    let if_let_then_else = tree::typed::Expression::IfLetThenElse(
                        nullable,
                        Some(name),
                        consequence,
                        alternative,
                    );

                    Ok(Self::Output::new(if_let_then_else, branch_type))
                } else {
                    let nullable = r_value(*nullable)?;
                    let nullable = nullable.analyze(ctx)?;
                    let inner = nullable_type(ctx.type_context.get(nullable.r#type))?;

                    let branch_type = ctx.type_context.new_hole();

                    let consequence = if let Some(name) = &refined {
                        ctx.scope(name, (Bind::Local, inner), |ctx| {
                            check_expression(ctx, *consequence, branch_type)
                        })?
                    } else {
                        check_expression(ctx, *consequence, branch_type)?
                    };

                    let alternative = check_expression(ctx, *alternative, branch_type)?;

                    let if_let_then_else = tree::typed::Expression::IfLetThenElse(
                        nullable,
                        refined,
                        consequence,
                        alternative,
                    );

                    Ok(Self::Output::new(if_let_then_else, branch_type))
                }
            }
            tree::ast::Expression::Seq(a, b) => {
                let a = check_expression(ctx, *a, VOID_TYPE)?;
                let b = b.analyze(ctx)?;
                let seq_type = b.r#type;

                let seq = tree::typed::Expression::Seq(a, b);

                Ok(Self::Output::new(seq, seq_type))
            }
            tree::ast::Expression::Cascade(receiver, messages) => {
                assert!(!messages.is_empty());

                let receiver = receiver.analyze(ctx)?;
                let (class_type, types) = class_type(ctx.type_context.get(receiver.r#type))?;

                let mut new_messages = vec![];
                let mut return_type = VOID_TYPE;

                for (selector, arguments) in messages {
                    let selector = selector.selector();

                    let method = ctx.lookup_instance_method(class_type, selector.clone())?;

                    // TODO: create an instantiate_method function
                    let method_param_types = method
                        .param_types
                        .into_iter()
                        .map(|t| ctx.instantiate(t, &types))
                        .collect::<Vec<_>>();
                    // let method_return_type = method.return_type.instantiate(&types);
                    let method_return_type = ctx.instantiate(method.return_type, &types);

                    assert!(method_param_types.len() == arguments.len());

                    let arguments = arguments
                        .into_iter()
                        .map(|a| a.analyze(ctx))
                        .collect::<Result<Vec<_>, _>>()?;

                    for (a, b) in arguments.iter().zip(method_param_types.iter()) {
                        ctx.check_type(a.r#type, *b)?;
                    }

                    new_messages.push((selector, arguments));
                    return_type = method_return_type;
                }

                let cascade = tree::typed::Expression::Cascade(receiver, new_messages);

                Ok(Self::Output::new(cascade, return_type))
            }
            tree::ast::Expression::Pipe(initial, calls) => {
                let initial = initial.analyze(ctx)?;

                let mut current_type = initial.r#type;

                let mut new_calls = vec![];

                for (selector, arguments) in calls {
                    let selector = selector.selector();

                    let (class_type, types) = class_type(ctx.type_context.get(current_type))?;

                    let method = ctx.lookup_instance_method(class_type, selector.clone())?;
                    // TODO: create an instantiate_method function
                    let method_param_types = method
                        .param_types
                        .into_iter()
                        .map(|t| ctx.instantiate(t, &types))
                        .collect::<Vec<_>>();
                    // let method_return_type = method.return_type.instantiate(&types);
                    let method_return_type = ctx.instantiate(method.return_type, &types);

                    assert!(method_param_types.len() == arguments.len());

                    let arguments = arguments
                        .into_iter()
                        .map(|a| a.analyze(ctx))
                        .collect::<Result<Vec<_>, _>>()?;

                    for (a, b) in arguments.iter().zip(method_param_types.iter()) {
                        ctx.check_type(a.r#type, *b)?;
                    }

                    new_calls.push((selector, arguments));

                    current_type = method_return_type;
                }

                let pipe = tree::typed::Expression::Pipe(initial, new_calls);

                Ok(Self::Output::new(pipe, current_type))
            }
            tree::ast::Expression::Assignment(field, new_value) => match l_value(*field)? {
                tree::ast::Expression::Field(name) => {
                    let Ok((Bind::Field, t)) = ctx.lookup_local(&format!("@{name}")) else {
                        Err(AnalysisError::ExpectedFieldVariable)?
                    };

                    let new_value = check_expression(ctx, *new_value, t)?;

                    let field_set = tree::typed::Expression::Store(name, new_value);

                    Ok(Self::Output::new(field_set, VOID_TYPE))
                }
                tree::ast::Expression::Variable(name) => {
                    let hole = ctx.type_context.new_hole();
                    let value = check_expression(ctx, *new_value, hole)?;

                    if value.r#type.is_void() {
                        Err(AnalysisError::AssignmentToVoid)?
                    }

                    ctx.bind(&name, (Bind::Local, value.r#type));
                    // ctx.scope(&name, value, scope)

                    let r#let = tree::typed::Expression::Let(name, value);

                    Ok(Self::Output::new(r#let, VOID_TYPE))
                }
                _ => unreachable!(),
            },
            tree::ast::Expression::Call(receiver, selector, arguments) => {
                // if receiver is referencing a class name generate a ClassCall
                let selector = selector.selector();

                let arguments = arguments
                    .into_iter()
                    .map(|a| a.analyze(ctx))
                    .collect::<Result<Vec<_>, _>>()?;

                if let tree::ast::Expression::Variable(name) = &*receiver
                    && let Ok(class) = ctx.lookup_class(name)
                {
                    let method = ctx.lookup_class_method(class.class_type, selector.clone())?;

                    assert!(method.param_types.len() == arguments.len());

                    for (a, b) in arguments.iter().zip(method.param_types.iter()) {
                        ctx.check_type(a.r#type, *b)?;
                    }

                    let class_call =
                        tree::typed::Expression::ClassCall(name.clone(), selector, arguments);

                    Ok(Self::Output::new(class_call, method.return_type))
                } else {
                    let receiver = receiver.analyze(ctx)?;
                    let (class_type, types) = class_type(ctx.type_context.get(receiver.r#type))?;
                    println!("class_type = {class_type:?} with {types:?}");

                    let method = ctx.lookup_instance_method(class_type, selector.clone())?;

                    // TODO: create an instantiate_method function
                    let method_param_types = method
                        .param_types
                        .into_iter()
                        .map(|t| ctx.instantiate(t, &types))
                        .collect::<Vec<_>>();
                    // let method_return_type = method.return_type.instantiate(&types);
                    let method_return_type = ctx.instantiate(method.return_type, &types);
                    // println!("method_return_type = {:?}", method_return_type);

                    assert!(method_param_types.len() == arguments.len());

                    for (a, b) in arguments.iter().zip(method_param_types.iter()) {
                        ctx.check_type(a.r#type, *b)?;
                    }

                    let instance_call =
                        tree::typed::Expression::InstanceCall(receiver, selector, arguments);

                    Ok(Self::Output::new(instance_call, method_return_type))
                }
            }
            tree::ast::Expression::New(class_name, types, field_init) => {
                let analyzed_types = types
                    .into_iter()
                    .map(|t| analyze_type(ctx, t))
                    .collect::<Result<Vec<_>, _>>()?;
                let class = ctx.instantiate_class(&class_name, analyzed_types.clone())?;

                let expected_fields = class.fields;

                if expected_fields.len() != field_init.len() {
                    Err(AnalysisError::ConstructorInitError)?
                }

                let mut field_init_map =
                    std::collections::HashMap::<String, tree::ast::Expression>::from_iter(
                        field_init,
                    );

                let mut ordered_fields = vec![];

                for (name, t) in expected_fields {
                    let init = match field_init_map.remove(&name) {
                        Some(val) => val,
                        None => Err(AnalysisError::FieldInitError {
                            missing: name.clone(),
                        })?,
                    };
                    let init = check_expression(ctx, init, t)?;
                    ordered_fields.push((name, init));
                }

                let instantiate = tree::typed::Expression::New(class_name, ordered_fields);

                Ok(Self::Output::new(instantiate, class.type_id))
            }
            tree::ast::Expression::Group(e) => e.analyze(ctx),
        }
    }
}

fn l_value(tree: tree::ast::Expression) -> Result<tree::ast::Expression, AnalysisError> {
    match &tree {
        tree::ast::Expression::Field(_) | tree::ast::Expression::Variable(_) => Ok(tree),
        _ => Err(AnalysisError::ExpectedLValue),
    }
}

fn r_value(tree: tree::ast::Expression) -> Result<tree::ast::Expression, AnalysisError> {
    match &tree {
        tree::ast::Expression::Assignment(..) => Err(AnalysisError::ExpectedLValue),
        tree::ast::Expression::Variable(..)
        | tree::ast::Expression::Field(..)
        | tree::ast::Expression::Constant(..)
        | tree::ast::Expression::SelfRef
        | tree::ast::Expression::Err(..)
        | tree::ast::Expression::Propagate(..)
        | tree::ast::Expression::IfThenElse(..)
        | tree::ast::Expression::IfLetThenElse(..)
        | tree::ast::Expression::Seq(..)
        | tree::ast::Expression::Cascade(..)
        | tree::ast::Expression::Pipe(..)
        | tree::ast::Expression::Call(..)
        | tree::ast::Expression::New(..)
        | tree::ast::Expression::Group(..) => Ok(tree),
    }
}

fn class_type(a: &Type) -> Result<(ClassType, Vec<TypeId>), AnalysisError> {
    if let Type::Class(class_type, types) = a {
        Ok((*class_type, types.clone()))
    } else {
        Err(AnalysisError::ExpectedClass)
    }
}

fn nullable_type(t: &Type) -> Result<TypeId, AnalysisError> {
    if let Type::Nullable(inner) = t {
        Ok(*inner)
    } else {
        Err(AnalysisError::ExpectedNullable { got: t.clone() })
    }
}

fn analyze_option_type(
    ctx: &mut Context,
    t: Option<tree::ast::Type>,
) -> Result<TypeId, AnalysisError> {
    t.map(|inner| analyze_type(ctx, inner))
        .unwrap_or_else(|| Ok(VOID_TYPE))
}

fn analyze_type(ctx: &mut Context, t: tree::ast::Type) -> Result<TypeId, AnalysisError> {
    match t {
        tree::ast::Type::Int => Ok(INT_TYPE),
        tree::ast::Type::Bool => Ok(BOOL_TYPE),
        tree::ast::Type::Str => Ok(STR_TYPE),
        tree::ast::Type::Void => Ok(VOID_TYPE),
        tree::ast::Type::Named(name, args)
            if args.is_empty()
                && let Ok(t) = ctx.lookup_type_variable(&name) =>
        {
            Ok(t)
        }
        tree::ast::Type::Named(name, args) => {
            let class = ctx.lookup_class(&name)?;
            assert!(class.generics.len() == args.len());

            let args = args
                .into_iter()
                .map(|a| analyze_type(ctx, a))
                .collect::<Result<Vec<_>, _>>()?;

            let instance = ctx.instantiate_class(&name, args.clone())?;

            Ok(instance.type_id)
        }
        tree::ast::Type::Err(s, e) => {
            let success = analyze_type(ctx, *s)?;
            let err = analyze_type(ctx, *e)?;
            Ok(ctx.type_context.put(Type::Err(success, err)))
        }
        tree::ast::Type::Nullable(inner) => {
            let inner = analyze_type(ctx, *inner)?;
            Ok(ctx.type_context.put(Type::Nullable(inner)))
        }
        tree::ast::Type::Hole => Ok(ctx.type_context.new_hole()),
    }
}

fn declare_class(
    class: &tree::ast::ClassDefinition,
    mut ctx: Context,
) -> Result<Context, AnalysisError> {
    let class_type = ClassType(ctx.classes.len() as u32);

    ctx.classes.insert(
        class.class_name.clone(),
        Class::non_defined(class_type, &class.generics),
    );

    Ok(ctx)
}

fn define_class(
    class: tree::ast::ClassDefinition,
    ctx: &mut Context,
) -> Result<tree::typed::ClassDefinition, AnalysisError> {
    let mut this_class = ctx.lookup_class(&class.class_name)?;
    let class_type = this_class.class_type;

    {
        // println!("{:?}", this_class.generics);
        for (id, name) in (0u32..).zip(this_class.generics.iter()) {
            let t = ctx.type_context.put(Type::TypeVar(TypeVar(id)));
            this_class.type_vars.push(t);
            ctx.bind_type_variable(name, t);
        }

        for (name, t) in class.fields.iter() {
            let t = analyze_type(ctx, t.clone())?;
            // println!("{name} = {t:?}");
            this_class.fields.push((name.clone(), t))
        }

        println!(
            "{} with id {:?} has fields {:?}",
            class.class_name, class_type, class.fields
        );

        ctx.type_variables.clear();
    }

    let fields = this_class.fields.clone();
    ctx.classes.insert(class.class_name.clone(), this_class);

    Ok(tree::typed::ClassDefinition {
        class_type,
        class_name: class.class_name,
        fields,
    })
}

fn declare_method(
    method: tree::ast::MethodDeclaration,
    mut ctx: Context,
) -> Result<Context, AnalysisError> {
    let class = ctx.lookup_class(&method.receiver)?;

    let (param_types, return_type) = {
        // for (id, name) in class.generics.iter().enumerate() {
        //     // TODO: we are probably wasting type insertions
        //     let t = ctx.type_context.insert_type(Type::TypeVar(TypeVar(id)));
        //     ctx.bind_type_variable(name, t);
        // }
        for (name, tv) in class.generics.iter().zip(class.type_vars.iter()) {
            ctx.bind_type_variable(name, *tv);
        }

        let param_types = method
            .parameters
            .iter()
            .cloned()
            .map(|t| analyze_type(&mut ctx, t))
            .collect::<Result<Vec<_>, _>>()?;
        let return_type = analyze_option_type(&mut ctx, method.body.clone())?;

        ctx.type_variables.clear();

        (param_types, return_type)
    };

    let method_ = Method {
        param_types,
        return_type,
    };

    let assoc = match method.method_type {
        tree::ast::MethodType::Class => &mut ctx.class_methods,
        tree::ast::MethodType::Instance => &mut ctx.instance_methods,
    };
    assoc.insert((class.class_type, method.selector.clone()), method_);

    Ok(ctx)
}

fn define_method(
    method: tree::ast::MethodDefinition,
    ctx: &mut Context,
) -> Result<tree::typed::MethodDefinition, AnalysisError> {
    let class = ctx.lookup_class(&method.receiver)?;

    // let mut generics = Vec::new();
    // for (id, name) in class.generics.iter().enumerate() {
    //     // TODO: we are probably wasting type insertions
    //     let g = ctx.type_context.insert_type(Type::TypeVar(TypeVar(id)));
    //     ctx.bind_type_variable(name, g);
    //     generics.push(g);
    // }
    for (name, tv) in class.generics.iter().zip(class.type_vars.iter()) {
        ctx.bind_type_variable(name, *tv);
    }

    let method_type = match method.method_type {
        tree::ast::MethodType::Class => {
            ctx.lookup_class_method(class.class_type, method.selector.clone())
        }
        tree::ast::MethodType::Instance => {
            ctx.lookup_instance_method(class.class_type, method.selector.clone())
        }
    };
    let method_type = method_type.map_err(|e| match e {
        AnalysisError::UnboundClassMethod(s) | AnalysisError::UnboundInstanceMethod(s) => {
            AnalysisError::MissingDeclaration(s)
        }
        _ => unreachable!(),
    })?;

    let body = {
        if matches!(method.method_type, tree::ast::MethodType::Instance) {
            ctx.locals.insert(
                String::from("self"),
                (
                    Bind::Local,
                    ctx.type_context
                        .put(Type::Class(class.class_type, class.type_vars)),
                ),
            );

            for (a, b) in class.fields.iter().cloned() {
                _ = ctx.bind(&format!("@{a}"), (Bind::Field, b));
            }
        }
        for (a, b) in method.parameters.iter().zip(method_type.param_types.iter()) {
            _ = ctx.bind(a, (Bind::Local, *b));
        }

        enum Propagation {
            Err(Option<TypeId>),
            Nullable(Option<TypeId>),
            None,
        }
        let prev_propagation = match ctx.type_context.get(method_type.return_type) {
            Type::Err(_, err) => {
                Propagation::Err(std::mem::replace(&mut ctx.expected_error, Some(*err)))
            }
            Type::Nullable(inner) => {
                Propagation::Nullable(std::mem::replace(&mut ctx.expected_nullable, Some(*inner)))
            }
            _ => Propagation::None,
        };

        // let prev_err_type = std::mem::replace(&mut ctx.expected_error, expected_error);
        let body = check_expression(ctx, method.body, method_type.return_type)?;
        match prev_propagation {
            Propagation::Err(type_id) => ctx.expected_error = type_id,
            Propagation::Nullable(type_id) => ctx.expected_nullable = type_id,
            Propagation::None => {}
        };
        ctx.locals.clear();
        body
    };

    ctx.type_variables.clear();

    Ok(tree::typed::MethodDefinition {
        method_type: method.method_type.into(),
        receiver: method.receiver.clone(),
        selector: method.selector.clone(),
        parameters: method.parameters.clone(),
        parameter_types: method_type.param_types.clone(),
        return_type: method_type.return_type,
        body,
    })
}

// TODO: should assert that 'Main main' exists and has signature '[] => void'
pub fn analyze_program(
    tree: tree::ast::Program,
) -> Result<(tree::typed::Program, Context), AnalysisError> {
    let decls = tree.0;

    let mut ctx = Context {
        classes: BTreeMap::new(),

        instance_methods: BTreeMap::new(),
        class_methods: BTreeMap::new(),
        class_instantiations: BTreeMap::new(),

        locals: BTreeMap::new(),

        type_variables: BTreeMap::new(),

        type_context: TypeContext::new(),
        expected_error: None,
        expected_nullable: None,
    };

    // let string_class = {
    //     let string_class = context.new_class();
    //     context.classes.insert(
    //         String::from("String"),
    //         Class::non_defined(string_class, &[]).with_field(String::from("inner"), STR_TYPE),
    //     );
    //     context.class_methods.insert(
    //         (string_class, Selector::new().push("str")),
    //         Method {
    //             param_types: vec![STR_TYPE],
    //             return_type: Type::Class(string_class, vec![]),
    //         },
    //     );
    //     context.instance_methods.insert(
    //         (string_class, Selector::new().push("with")),
    //         Method {
    //             param_types: vec![Type::Class(string_class, vec![])],
    //             return_type: Type::Class(string_class, vec![]),
    //         },
    //     );

    //     string_class
    // };
    // {
    //     let io_class = context.new_class();
    //     context
    //         .classes
    //         .insert(String::from("IO"), Class::non_defined(io_class, &[]));

    //     context.class_methods.insert(
    //         (io_class, Selector::new().push("print-line")),
    //         Method {
    //             param_types: vec![Type::Class(string_class, vec![])],
    //             return_type: Type::Void,
    //         },
    //     );
    // }

    let mut top_levels = Vec::new();

    let (class_defs, method_decls, method_defs) = extract_top_levels(decls);

    for class_definition in class_defs.iter() {
        ctx = declare_class(class_definition, ctx)?
    }

    for class_definition in class_defs.into_iter() {
        let c = define_class(class_definition, &mut ctx)?;
        top_levels.push(tree::typed::TopLevel::ClassDefinition(c));
    }

    for method_declaration in method_decls.into_iter() {
        ctx = declare_method(method_declaration, ctx)?
    }

    for method_definition in method_defs.into_iter() {
        let md = define_method(method_definition, &mut ctx)?;
        top_levels.push(tree::typed::TopLevel::MethodDefinition(md));
    }

    fn extract_top_levels(
        decls: Vec<tree::ast::TopLevel>,
    ) -> (
        Vec<crate::tree::ast::ClassDefinition>,
        Vec<crate::tree::ast::MethodDeclaration>,
        Vec<crate::tree::ast::MethodDefinition>,
    ) {
        use tree::ast::TopLevel::*;

        let mut class_defs = Vec::new();
        let mut method_decls = Vec::new();
        let mut method_defs = Vec::new();

        for top_level in decls.into_iter() {
            match top_level {
                ClassDefinition(class_definition) => class_defs.push(class_definition),
                MethodDeclaration(method_declaration) => method_decls.push(method_declaration),
                MethodDefinition(method_definition) => method_defs.push(method_definition),
            }
        }

        (class_defs, method_decls, method_defs)
    }

    Ok((tree::typed::Program(top_levels), ctx))
}

#[cfg(test)]
mod test {
    use crate::{lexer::Lexer, parser::Parser, sema::analyze_program};

    #[test]
    fn test_analyze_program() {
        let source = include_str!("../examples/simple.moo");
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let program = parser.parse_program().unwrap();

        match analyze_program(program) {
            Ok((_, ctx)) => println!("{ctx:?}"),
            Err(e) => eprintln!("{e:?}"),
        }
    }
}
