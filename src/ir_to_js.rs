use crate::{shared, tree::ir};

pub fn ir_program_to_js(program: &ir::Program) -> std::io::Result<String> {
    let mut w = std::io::BufWriter::new(Vec::with_capacity(16));

    for class in program.classes.iter() {
        ir_class_to_js(&mut w, program, class)?;
    }

    for method in program.methods.iter() {
        ir_method_to_js(&mut w, program, method)?;
    }

    if let Some(entrypoint) = program.entrypoint {
        use std::io::Write;
        let method = &program.methods[entrypoint.0 as usize];
        let selector = &method.selector;
        let class_name = &program.classes[method.receiver.0 as usize].name;
        writeln!(&mut w, "{class_name}['__{selector}']()")?;
    }

    Ok(String::from_utf8_lossy(w.buffer()).to_string())
}

fn ir_class_to_js(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    class: &ir::Class,
) -> std::io::Result<()> {
    let fields = class
        .fields
        .iter()
        .map(|id| prog.fields[id.0 as usize].name.as_str())
        .collect::<Vec<_>>();
    let field_args = fields.join(", ");

    writeln!(f, "// class {}", class.name)?;
    write!(f, "function {}({}) {{", class.name, field_args)?;
    for field in fields {
        write!(f, "this.{} = {};", field, field)?;
    }
    writeln!(f, "}}")
}

fn ir_method_to_js(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    method: &ir::Method,
) -> std::io::Result<()> {
    match method.method_type {
        ir::MethodType::Class => class_method_to_js(f, prog, method),
        ir::MethodType::Instance => instance_method_to_js(f, prog, method),
    }
}

fn hoist(f: &mut impl std::io::Write, locals: usize, params: usize) -> std::io::Result<()> {
    for i in params..locals {
        write!(f, "var X{i};")?;
    }
    Ok(())
}

fn instance_method_to_js(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    method: &ir::Method,
) -> std::io::Result<()> {
    let class_name = &prog.classes[method.receiver.0 as usize].name;
    let selector = &method.selector;
    let parameters = &method.parameters;
    let parameter_names = parameters
        .iter()
        .enumerate()
        .map(|(i, _)| format!("X{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let locals = method.locals;

    writeln!(f, "// def {class_name} {selector} @locals: {locals}")?;
    write!(
        f,
        "{class_name}.prototype['__{selector}'] = function({parameter_names}) {{"
    )?;
    hoist(f, method.locals, method.parameters.len())?;
    write!(f, "return ")?;
    compile_expr(f, prog, &method.body)?;
    writeln!(f, "}}")
}

fn class_method_to_js(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    method: &ir::Method,
) -> std::io::Result<()> {
    let class_name = &prog.classes[method.receiver.0 as usize].name;
    let selector = &method.selector;
    let parameters = &method.parameters;
    let parameter_names = parameters
        .iter()
        .enumerate()
        .map(|(i, _)| format!("X{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let locals = method.locals;

    writeln!(f, "// def {class_name} {selector} @locals: {locals}")?;
    write!(
        f,
        "{class_name}['__{selector}'] = ({parameter_names}) => {{"
    )?;
    hoist(f, method.locals, method.parameters.len())?;
    write!(f, "return ")?;
    compile_expr(f, prog, &method.body)?;
    writeln!(f, "}}")
}

fn compile_expr(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    expr: &ir::Expr,
) -> std::io::Result<()> {
    match expr {
        ir::Expr::Variable(local) => compile_variable(f, local.0),
        ir::Expr::Constant(constant) => compile_constant(f, constant),
        // ir::Expr::SelfRef => write!(f, "this"),
        ir::Expr::Let(local, expr) => compile_let(f, prog, local, expr),
        ir::Expr::If(condition, consequence, alternative) => {
            compile_expr(f, prog, condition)?;
            write!(f, " ? ")?;
            compile_expr(f, prog, consequence)?;
            write!(f, " : ")?;
            compile_expr(f, prog, alternative)
        }
        ir::Expr::IfNotNull(condition, consequence, alternative) => {
            compile_expr(f, prog, condition)?;
            write!(f, " !== null ? ")?;
            compile_expr(f, prog, consequence)?;
            write!(f, " : ")?;
            compile_expr(f, prog, alternative)
        }
        ir::Expr::Seq(efct, next) => {
            let mut next = next;

            write!(f, "(() => {{")?;
            compile_expr(f, prog, efct)?;
            while let ir::Expr::Seq(x, y) = &**next {
                next = y;
                write!(f, ";")?;
                compile_expr(f, prog, x)?;
            }
            write!(f, ";")?;
            write!(f, "return ")?;
            compile_expr(f, prog, next)?;
            write!(f, "}})()")
        }
        ir::Expr::FieldGet(receiver, field_id, _) => {
            let field_name = &prog.fields[field_id.0 as usize].name;
            compile_expr(f, prog, receiver)?;
            write!(f, ".{field_name}")
        }
        ir::Expr::FieldSet(receiver, field_id, _, expr) => {
            let field_name = &prog.fields[field_id.0 as usize].name;
            compile_expr(f, prog, receiver)?;
            write!(f, ".{field_name} = ")?;
            compile_expr(f, prog, expr)
        }
        ir::Expr::InstanceCall(receiver, method_id, exprs) => {
            let method = &prog.methods[method_id.0 as usize];
            // let is_unary = method.parameters.is_empty();
            let selector = &method.selector;

            compile_expr(f, prog, receiver)?;

            // if is_unary {
            //     write!(f, "['{selector}']")?;
            //     return Ok(());
            // }

            // write!(f, "['__{selector}'](")?;
            compile_selector(f, selector)?;
            write!(f, "(")?;
            for (i, e) in exprs.iter().enumerate() {
                if i != 0 {
                    write!(f, ", ")?;
                }
                compile_expr(f, prog, e)?;
            }
            write!(f, ")")
        }
        ir::Expr::ClassCall(class_id, method_id, exprs) => {
            let class_name = &prog.classes[class_id.0 as usize].name;
            let selector = &prog.methods[method_id.0 as usize].selector;

            write!(f, "{class_name}")?;
            compile_selector(f, selector)?;
            write!(f, "(")?;
            for (i, e) in exprs.iter().enumerate() {
                if i != 0 {
                    write!(f, ", ")?;
                }
                compile_expr(f, prog, e)?;
            }
            write!(f, ")")
        }
        ir::Expr::Instantiate(class_id, exprs) => {
            let class_name = &prog.classes[class_id.0 as usize].name;
            write!(f, "(new {class_name}(")?;
            for (i, e) in exprs.iter().enumerate() {
                if i != 0 {
                    write!(f, ", ")?;
                }
                compile_expr(f, prog, e)?;
            }
            write!(f, "))")
        }
        ir::Expr::Err(_) => Ok(()),
        ir::Expr::UnwrapErr(_) => Ok(()),
        ir::Expr::UnwrapNull(_) => Ok(()),
    }
}

fn compile_selector(
    f: &mut impl std::io::Write,
    selector: &shared::Selector,
) -> std::io::Result<()> {
    write!(f, "['__{selector}']")
}

fn compile_variable(f: &mut impl std::io::Write, local: u32) -> std::io::Result<()> {
    write!(f, "X{local}")
}

fn compile_constant(f: &mut impl std::io::Write, constant: &ir::Constant) -> std::io::Result<()> {
    match constant {
        ir::Constant::Null => write!(f, "null"),
        ir::Constant::Int(i) => write!(f, "{i}"),
        ir::Constant::Bool(b) => write!(f, "{b}"),
        ir::Constant::Str(s) => write!(f, "{s:?}"),
    }
}

fn compile_let(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    local: &ir::Local,
    expr: &ir::Expr,
) -> Result<(), std::io::Error> {
    write!(f, "X{} = ", local.0)?;
    compile_expr(f, prog, expr)
}
