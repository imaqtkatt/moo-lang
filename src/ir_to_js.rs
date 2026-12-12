use crate::tree::ir;

pub fn ir_program_to_js(program: ir::Program) -> std::io::Result<String> {
    let mut buf = Vec::with_capacity(16);
    let mut w = std::io::BufWriter::new(&mut buf);

    for class in program.classes.iter() {
        ir_class_to_js(&mut w, &program, class)?;
    }

    for method in program.methods.iter() {
        ir_method_to_js(&mut w, &program, method)?;
    }

    if let Some(entrypoint) = program.entrypoint {
        use std::io::Write;
        let method = &program.methods[entrypoint.0 as usize];
        let selector = &method.selector;
        let class_name = &program.classes[method.receiver.0 as usize].name;
        writeln!(&mut w, "{class_name}['{selector}']()")?;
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
    writeln!(f, "function {}({}) {{", class.name, field_args)?;
    for field in fields {
        writeln!(f, "  this.{} = {};", field, field)?;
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
        writeln!(f, "  var X{i};")?;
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
    writeln!(
        f,
        "{class_name}.prototype['{selector}'] = function({parameter_names}) {{"
    )?;
    hoist(f, method.locals, method.parameters.len())?;
    write!(f, "  return ")?;
    ir_expr_to_js(f, prog, &method.body)?;
    writeln!(f, "\n}}")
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
    writeln!(f, "{class_name}['{selector}'] = ({parameter_names}) => {{")?;
    hoist(f, method.locals, method.parameters.len())?;
    write!(f, "  return ")?;
    ir_expr_to_js(f, prog, &method.body)?;
    writeln!(f, "\n}}")
}

fn ir_expr_to_js(
    f: &mut impl std::io::Write,
    prog: &ir::Program,
    expr: &ir::Expr,
) -> std::io::Result<()> {
    match expr {
        ir::Expr::Variable(local) => write!(f, "X{}", local.0),
        ir::Expr::Constant(constant) => match constant {
            ir::Constant::Null => write!(f, "null"),
            ir::Constant::Int(i) => write!(f, "{i}"),
            ir::Constant::Bool(b) => write!(f, "{b}"),
            ir::Constant::Str(s) => write!(f, "{s:?}"),
        },
        ir::Expr::SelfRef => write!(f, "this"),
        ir::Expr::Let(local, expr) => {
            write!(f, "X{} = ", local.0)?;
            ir_expr_to_js(f, prog, expr)
        }
        ir::Expr::If(condition, consequence, alternative) => {
            ir_expr_to_js(f, prog, condition)?;
            write!(f, " ? ")?;
            ir_expr_to_js(f, prog, consequence)?;
            write!(f, " : ")?;
            ir_expr_to_js(f, prog, alternative)
        }
        ir::Expr::IfNotNull(condition, consequence, alternative) => {
            ir_expr_to_js(f, prog, condition)?;
            write!(f, " !== null ? ")?;
            ir_expr_to_js(f, prog, consequence)?;
            write!(f, " : ")?;
            ir_expr_to_js(f, prog, alternative)
        }
        ir::Expr::Seq(efct, next) => {
            let mut next = next;

            writeln!(f, "(() => {{")?;
            ir_expr_to_js(f, prog, efct)?;
            while let ir::Expr::Seq(x, y) = &**next {
                next = y;
                writeln!(f, ";")?;
                ir_expr_to_js(f, prog, x)?;
            }
            writeln!(f, ";")?;
            write!(f, "return ")?;
            ir_expr_to_js(f, prog, next)?;
            writeln!(f, "\n}})()")
        }
        ir::Expr::FieldGet(receiver, field_id, _) => {
            let field_name = &prog.fields[field_id.0 as usize].name;
            ir_expr_to_js(f, prog, receiver)?;
            write!(f, ".{field_name}")
        }
        ir::Expr::FieldSet(receiver, field_id, _, expr) => {
            let field_name = &prog.fields[field_id.0 as usize].name;
            ir_expr_to_js(f, prog, receiver)?;
            write!(f, ".{field_name} = ")?;
            ir_expr_to_js(f, prog, expr)
        }
        ir::Expr::InstanceCall(receiver, method_id, exprs) => {
            let method = &prog.methods[method_id.0 as usize];
            let is_unary = method.parameters.is_empty();
            let selector = &method.selector;

            ir_expr_to_js(f, prog, receiver)?;

            if is_unary {
                write!(f, "['{selector}']")?;
                return Ok(());
            }

            write!(f, "['{selector}'](")?;
            for (i, e) in exprs.iter().enumerate() {
                if i != 0 {
                    write!(f, ", ")?;
                }
                ir_expr_to_js(f, prog, e)?;
            }
            write!(f, ")")
        }
        ir::Expr::ClassCall(class_id, method_id, exprs) => {
            let class_name = &prog.classes[class_id.0 as usize].name;
            let selector = &prog.methods[method_id.0 as usize].selector;

            write!(f, "{class_name}['{selector}'](")?;
            for (i, e) in exprs.iter().enumerate() {
                if i != 0 {
                    write!(f, ", ")?;
                }
                ir_expr_to_js(f, prog, e)?;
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
                ir_expr_to_js(f, prog, e)?;
            }
            write!(f, "))")
        }
    }
}
