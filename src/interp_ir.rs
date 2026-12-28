use crate::{shared::Selector, tree::ir};

#[derive(Clone)]
pub enum Value {
    Raw(RawValue),
    Tagged(TaggedValue),
}

impl Value {
    pub const fn null() -> Self {
        Self::Tagged(TaggedValue::Null)
    }

    pub const fn int(i: i32) -> Self {
        Self::Raw(RawValue::Int(i))
    }

    pub const fn str(s: String) -> Self {
        Self::Tagged(TaggedValue::Str(s))
    }

    pub const fn err(e: Box<Value>) -> Self {
        Self::Tagged(TaggedValue::Err(e))
    }
}

#[derive(Clone, Copy)]
pub enum RawValue {
    Int(i32),
}

#[derive(Clone, Debug)]
pub enum TaggedValue {
    Null,
    Str(String),
    Instance(Instance),
    Err(Box<Value>),
}

// #[derive(Debug)]
pub struct Instance {
    class: ir::ClassId,
    fields: std::rc::Rc<std::cell::RefCell<Vec<Value>>>,
}

impl Clone for Instance {
    fn clone(&self) -> Self {
        Self {
            class: self.class,
            fields: std::rc::Rc::clone(&self.fields),
        }
    }
}

impl Instance {
    fn instantiate(class_id: ir::ClassId, fields: Vec<Value>) -> Self {
        Self {
            class: class_id,
            fields: std::rc::Rc::new(std::cell::RefCell::new(fields)),
        }
    }
}

impl std::fmt::Debug for Instance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{{{:?}}}", self.fields.borrow())
    }
}

#[allow(unused)]
pub struct Env<'env> {
    frames: Vec<Frame>,

    classes: &'env [ir::Class],
    methods: &'env [ir::Method],
    fields: &'env [ir::Field],
}

#[derive(Debug)]
struct Frame {
    #[allow(unused)]
    curr_class: ir::ClassId,
    #[allow(unused)]
    curr_method: ir::MethodId,

    locals: Vec<Value>,
}

type Stack = Vec<Value>;

impl Env<'_> {
    fn self_reg(&self) -> Value {
        unsafe { self.frames.last().unwrap_unchecked().locals[0].clone() }
    }

    fn get_local(&self, &ir::Local(idx): &ir::Local) -> Value {
        unsafe { self.frames.last().unwrap_unchecked().locals[idx as usize].clone() }
    }

    fn put_local(&mut self, &ir::Local(idx): &ir::Local, value: Value) {
        unsafe { self.frames.last_mut().unwrap_unchecked().locals[idx as usize] = value }
    }

    fn lookup_method(&self, &ir::MethodId(idx): &ir::MethodId) -> ir::Method {
        self.methods[idx as usize].clone()
    }

    const fn lookup_class(&self, ir::ClassId(idx): &ir::ClassId) -> &ir::Class {
        &self.classes[*idx as usize]
    }
}

fn eval_ir_constant(constant: &ir::Constant, stack: &mut Stack) -> EvalResult {
    stack.push(match constant {
        ir::Constant::Null => Value::null(),
        ir::Constant::Int(i) => Value::int(*i),
        ir::Constant::Bool(b) => Value::int(*b as i32),
        ir::Constant::Str(s) => Value::str(s.to_string()),
    });
    Ok(())
}

type EvalResult = std::result::Result<(), ()>;

fn eval_ir_expr(env: &mut Env, mut e: &ir::Expr, stack: &mut Stack) -> EvalResult {
    loop {
        match e {
            ir::Expr::Variable(local) => {
                let value = env.get_local(local);
                stack.push(value);
                break Ok(());
            }
            ir::Expr::Constant(constant) => break eval_ir_constant(constant, stack),
            // ir::Expr::SelfRef => unreachable!(),
            ir::Expr::Let(local, value) => {
                eval_ir_expr(env, value, stack)?;
                let evaled_value = unsafe { stack.pop().unwrap_unchecked() };
                env.put_local(local, evaled_value);
                break Ok(());
            }
            ir::Expr::If(condition, consequence, alternative) => {
                eval_ir_expr(env, condition, stack)?;
                let evaled_condition = unsafe { stack.pop().unwrap_unchecked() };
                let branch = match evaled_condition {
                    Value::Raw(RawValue::Int(1)) => consequence,
                    Value::Raw(RawValue::Int(0)) => alternative,
                    _ => unreachable!(),
                };
                e = branch;
                continue;
            }
            ir::Expr::Seq(a, b) => {
                eval_ir_expr(env, a, stack)?;
                e = b;
                continue;
            }
            ir::Expr::FieldGet(_instance, _field_id, offset) => {
                let Value::Tagged(TaggedValue::Instance(instance)) = env.self_reg() else {
                    unreachable!()
                };
                let fields = instance.fields.borrow();
                stack.push(fields[*offset as usize].clone());
                break Ok(());
            }
            ir::Expr::FieldSet(_receiver, _field_id, offset, value) => {
                eval_ir_expr(env, value, stack)?;
                let value = unsafe { stack.pop().unwrap_unchecked() };
                let Value::Tagged(TaggedValue::Instance(instance)) = env.self_reg() else {
                    unreachable!()
                };
                let mut fields = instance.fields.borrow_mut();
                fields[*offset as usize] = value;
                break Ok(());
            }
            ir::Expr::InstanceCall(receiver, method_id, arguments) => {
                let s = stack.len();
                eval_ir_expr(env, receiver, stack)?;
                let receiver = unsafe { stack.last().cloned().unwrap_unchecked() };
                let Value::Tagged(TaggedValue::Instance(..)) = receiver else {
                    unreachable!()
                };

                let method = env.lookup_method(method_id);
                eval_ir_many(env, arguments, stack)?;
                let arguments = stack.drain(s..).collect();
                break method_call(env, method, arguments, stack);
            }
            ir::Expr::ClassCall(_class_id, method_id, arguments) => {
                let method = env.lookup_method(method_id);
                let s = stack.len();
                eval_ir_many(env, arguments, stack)?;
                let arguments = stack.drain(s..).collect();
                break method_call(env, method, arguments, stack);
            }
            ir::Expr::Instantiate(class_id, init) => {
                let &ir::Class { id, .. } = env.lookup_class(class_id);
                let s = stack.len();
                eval_ir_many(env, init, stack)?;
                let init = stack.drain(s..).collect();
                stack.push(Value::Tagged(TaggedValue::Instance(Instance::instantiate(
                    id, init,
                ))));
                break Ok(());
            }
            ir::Expr::IfNotNull(nullable, consequence, alternative) => {
                eval_ir_expr(env, nullable, stack)?;
                let evaled_nullable = unsafe { stack.pop().unwrap_unchecked() };

                let branch = if let Value::Tagged(TaggedValue::Null) = evaled_nullable {
                    alternative
                } else {
                    consequence
                };

                e = branch;
            }
            ir::Expr::Err(e) => {
                eval_ir_expr(env, e, stack)?;
                let e = unsafe { stack.pop().unwrap_unchecked() };
                stack.push(Value::err(Box::new(e)));
                break Ok(());
            }
            ir::Expr::UnwrapErr(e) => {
                eval_ir_expr(env, e, stack)?;
                let e = unsafe { stack.last().unwrap_unchecked() };
                match e {
                    Value::Tagged(TaggedValue::Err(..)) => break Err(()),
                    _ => break Ok(()),
                }
            }
            ir::Expr::UnwrapNull(e) => {
                eval_ir_expr(env, e, stack)?;
                let e = unsafe { stack.last().unwrap_unchecked() };
                match e {
                    Value::Tagged(TaggedValue::Null) => break Err(()),
                    _ => break Ok(()),
                }
            }
        }
    }
}

fn eval_ir_many(env: &mut Env, exs: &[ir::Expression], stack: &mut Stack) -> EvalResult {
    exs.iter().try_for_each(|e| eval_ir_expr(env, e, stack))
}

fn method_call(
    env: &mut Env,
    method: ir::Method,
    arguments: Vec<Value>,
    stack: &mut Stack,
) -> EvalResult {
    let mut new_locals = {
        let mut v = Vec::with_capacity(method.locals);
        unsafe { v.set_len(method.locals) };
        v
    };

    for (slot, argument) in arguments.into_iter().enumerate() {
        new_locals[slot] = argument;
    }

    env.frames.push(Frame {
        curr_class: method.receiver,
        curr_method: method.id,
        locals: new_locals,
    });

    _ = eval_ir_expr(env, &method.body, stack);
    _ = env.frames.pop().unwrap();
    Ok(())
}

pub fn eval_ir_program(tree: &ir::Program) -> Stack {
    let env = Env {
        frames: vec![],
        classes: &tree.classes,
        methods: &tree.methods,
        fields: &tree.fields,
    };

    // rust programming moment
    let main_class = *env
        .classes
        .iter()
        .find_map(|c| if c.name == "Main" { Some(c.id) } else { None })
        .iter()
        .next()
        .unwrap();
    let main_method = env
        .methods
        .iter()
        .find(|m| m.receiver == main_class && m.selector == Selector::unary("main"))
        .cloned()
        .into_iter()
        .next()
        .unwrap();

    let mut env = env;
    let mut stack = vec![];

    _ = method_call(&mut env, main_method, vec![], &mut stack);

    stack
}

impl std::fmt::Debug for RawValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Int(i) = self;
        write!(f, "{i}")
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Raw(raw) => write!(f, "{raw:?}"),
            Self::Tagged(tagged) => write!(f, "{tagged:?}"),
        }
    }
}

#[cfg(test)]
mod test {
    use crate::interp_ir::eval_ir_program;

    #[test]
    fn test_interp_ir() {
        let source = include_str!("../examples/linked-list.moo");
        let lexer = crate::lexer::Lexer::new(source);
        let mut parser = crate::parser::Parser::new(lexer);
        let program = parser.parse_program().unwrap();
        let (analyzed, ctx) = crate::sema::analyze_program(program).unwrap();
        let (lowered, _) = crate::lowering::lower_program(analyzed, ctx.type_context);

        println!("{:?}", eval_ir_program(&lowered));
    }
}
