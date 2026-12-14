use crate::{shared::Selector, tree::ir};

#[derive(Clone, Debug)]
pub enum Value {
    Null,
    Int(i32),
    Bool(bool),
    Str(String),
    Instance(Instance),
}

impl Value {
    pub fn format(&self, env: &Env, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Int(i) => write!(f, "{i}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Str(s) => write!(f, "{s}"),
            Value::Instance(instance) => {
                let class = &env.classes[instance.class.0 as usize];
                write!(f, "{}", class.name)?;

                let fields = instance.fields.borrow();
                if fields.is_empty() {
                    return Ok(());
                }

                write!(f, "[")?;
                for (idx, value) in fields.iter().enumerate() {
                    if idx == 0 {
                        value.format(env, f)?;
                    } else {
                        write!(f, ", ")?;
                        value.format(env, f)?;
                    }
                }
                write!(f, "]")?;

                Ok(())
            }
        }
    }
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

    //
    classes: &'env [ir::Class],
    methods: &'env [ir::Method],
    fields: &'env [ir::Field],
}

#[allow(unused)]
struct Frame {
    curr_class: ir::ClassId,
    curr_method: ir::MethodId,

    self_reg: Value,
    locals: Vec<Value>,
}

impl Env<'_> {
    fn self_reg(&self) -> Value {
        let curr_frame = self.frames.len() - 1;
        self.frames[curr_frame].self_reg.clone()
    }

    fn get_local(&self, &ir::Local(idx): &ir::Local) -> Value {
        let curr_frame = self.frames.len() - 1;
        self.frames[curr_frame].locals[idx as usize].clone()
    }

    fn put_local(&mut self, &ir::Local(idx): &ir::Local, value: Value) {
        let curr_frame = self.frames.len() - 1;
        self.frames[curr_frame].locals[idx as usize] = value;
    }

    fn lookup_method(&self, &ir::MethodId(idx): &ir::MethodId) -> ir::Method {
        self.methods[idx as usize].clone()
    }

    fn lookup_class(&self, ir::ClassId(idx): &ir::ClassId) -> &ir::Class {
        &self.classes[*idx as usize]
    }
}

fn eval_ir_constant(constant: &ir::Constant) -> Value {
    match constant {
        ir::Constant::Null => Value::Null,
        ir::Constant::Int(i) => Value::Int(*i),
        ir::Constant::Bool(b) => Value::Bool(*b),
        ir::Constant::Str(s) => Value::Str(String::from(s)),
    }
}

fn eval_ir_expr(env: &mut Env, e: &ir::Expr) -> Value {
    match e {
        ir::Expr::Variable(local) => env.get_local(local),
        ir::Expr::Constant(constant) => eval_ir_constant(constant),
        ir::Expr::SelfRef => env.self_reg(),
        ir::Expr::Let(local, value) => {
            let evaled_value = eval_ir_expr(env, value);
            env.put_local(local, evaled_value);
            Value::Null
        }
        ir::Expr::If(condition, consequence, alternative) => {
            let evaled_condition = eval_ir_expr(env, condition);
            let branch = match evaled_condition {
                Value::Bool(true) => consequence,
                Value::Bool(false) => alternative,
                _ => unreachable!(),
            };
            eval_ir_expr(env, branch)
        }
        ir::Expr::Seq(a, b) => {
            eval_ir_expr(env, a);
            eval_ir_expr(env, b)
        }
        ir::Expr::FieldGet(_instance, _field_id, offset) => {
            let Value::Instance(instance) = env.self_reg() else {
                unreachable!()
            };
            let fields = instance.fields.borrow();
            fields[*offset as usize].clone()
        }
        ir::Expr::FieldSet(_receiver, _field_id, offset, value) => {
            let value = eval_ir_expr(env, value);
            let Value::Instance(instance) = env.self_reg() else {
                unreachable!()
            };
            let mut fields = instance.fields.borrow_mut();
            fields[*offset as usize] = value;
            Value::Null
        }
        ir::Expr::InstanceCall(receiver, method_id, arguments) => {
            let Value::Instance(receiver) = eval_ir_expr(env, receiver) else {
                unreachable!()
            };

            let method = env.lookup_method(method_id);
            let arguments = eval_ir_many(env, arguments);
            method_call(env, method, Value::Instance(receiver), arguments)
        }
        ir::Expr::ClassCall(_class_id, method_id, arguments) => {
            let method = env.lookup_method(method_id);
            let arguments = eval_ir_many(env, arguments);
            method_call(env, method, Value::Null, arguments)
        }
        ir::Expr::Instantiate(class_id, init) => {
            let &ir::Class { id, .. } = env.lookup_class(class_id);
            let init = eval_ir_many(env, init);
            Value::Instance(Instance::instantiate(id, init))
        }
        ir::Expr::IfNotNull(nullable, consequence, alternative) => {
            let evaled_nullable = eval_ir_expr(env, nullable);

            let branch = if let Value::Null = evaled_nullable {
                alternative
            } else {
                consequence
            };

            eval_ir_expr(env, branch)
        }
    }
}

fn eval_ir_many(env: &mut Env, exs: &[ir::Expression]) -> Vec<Value> {
    exs.iter().map(|e| eval_ir_expr(env, e)).collect()
}

fn method_call(env: &mut Env, method: ir::Method, new_self: Value, arguments: Vec<Value>) -> Value {
    let mut new_locals = vec![Value::Null; method.locals];

    for (slot, argument) in arguments.into_iter().enumerate() {
        new_locals[slot] = argument;
    }

    env.frames.push(Frame {
        curr_class: method.receiver,
        curr_method: method.id,
        self_reg: new_self,
        locals: new_locals,
    });

    let result = eval_ir_expr(env, &method.body);

    _ = env.frames.pop().unwrap();

    result
}

pub fn eval_ir_program(tree: &ir::Program) -> Value {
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

    method_call(&mut env, main_method, Value::Null, vec![])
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
