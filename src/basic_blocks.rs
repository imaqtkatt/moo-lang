use std::collections::BTreeMap;

use crate::tree::{bb, ir};

#[derive(Debug)]
struct Ctx<'ctx> {
    strings: Vec<String>,
    blocks: Vec<bb::Block>,
    registers: Vec<()>,

    methods: &'ctx BTreeMap<ir::MethodId, ir::Method>,
}

impl Ctx<'_> {
    pub fn method_returns_void(&self, method: u32) -> bool {
        self.methods[&ir::MethodId(method as usize)].return_type == crate::sema::VOID_TYPE
    }

    pub fn push(&mut self, block_id: bb::BlockId, instruction: bb::Instruction) {
        self.blocks[block_id.0].push(instruction)
    }

    pub fn terminate(&mut self, block_id: bb::BlockId, termination: bb::Termination) {
        self.blocks[block_id.0].terminate(termination);
    }

    pub fn new_value(&mut self) -> bb::Value {
        let id = self.registers.len();
        self.registers.push(());
        bb::Value::Value(id as u32)
    }

    pub fn new_block(&mut self) -> bb::BlockId {
        let id = bb::BlockId(self.blocks.len());
        self.blocks.push(bb::Block::new(id));
        id
    }

    pub fn push_string(&mut self, s: String) -> u32 {
        let idx = self.strings.len() as u32;
        self.strings.push(s);
        idx
    }
}

pub fn ir_method_to_bb(
    methods: &BTreeMap<ir::MethodId, ir::Method>,
    method: ir::Method,
) -> bb::Method {
    let mut ctx = Ctx {
        strings: vec![],
        blocks: vec![],
        registers: vec![],
        methods,
    };
    let mut method_blk = ctx.new_block();
    let main_block = method_blk;

    ir_expr_to_bb(&mut ctx, &mut method_blk, None, &method.body);

    bb::Method {
        id: bb::MethodId(method.id.0),
        receiver: bb::ClassId(method.receiver.0),
        selector: method.selector,
        method_type: match method.method_type {
            ir::MethodType::Class => bb::MethodType::Class,
            ir::MethodType::Instance => bb::MethodType::Instance,
        },
        parameters: method.parameters,
        return_type: method.return_type,
        locals: method.locals,
        main_block,
        blocks: ctx.blocks,
    }
}

fn ir_expr_to_bb(
    ctx: &mut Ctx,
    curr: &mut bb::BlockId,
    mut continuation: Option<bb::BlockId>,
    e: &ir::Expr,
) -> bb::Value {
    let ret = match e {
        ir::Expr::Variable(local) => {
            ctx.push(*curr, bb::Instruction::Load(bb::Local(local.0 as u32)));
            ctx.new_value()
        }
        ir::Expr::Constant(constant) => {
            let instr = match constant {
                ir::Constant::Null => bb::Instruction::Null,
                ir::Constant::Int(i) => bb::Instruction::Int(*i),
                ir::Constant::Bool(true) => bb::Instruction::Int(1),
                ir::Constant::Bool(false) => bb::Instruction::Int(0),
                ir::Constant::Str(s) => bb::Instruction::String(ctx.push_string(s.clone())),
            };
            ctx.push(*curr, instr);
            ctx.new_value()
        }
        ir::Expr::SelfRef => {
            ctx.push(*curr, bb::Instruction::SelfRef);
            bb::Value::SelfRef
        }
        ir::Expr::Let(local, expr) => {
            let instr = bb::Instruction::Store {
                local: bb::Local(local.0 as u32),
                src: ir_expr_to_bb(ctx, curr, continuation, expr),
            };
            ctx.push(*curr, instr);
            bb::Value::Unit
        }
        ir::Expr::If(cond, cons, altr) => {
            let cond = ir_expr_to_bb(ctx, curr, continuation, cond);

            let mut cons_blk = ctx.new_block();
            let mut altr_blk = ctx.new_block();
            let cont_blk = if let Some(cont) = continuation.take() {
                cont
            } else {
                ctx.new_block()
            };
            ctx.terminate(*curr, bb::Termination::Branch(cond, altr_blk, cons_blk));

            let cons = ir_expr_to_bb(ctx, &mut cons_blk, Some(cont_blk), cons);
            let altr = ir_expr_to_bb(ctx, &mut altr_blk, Some(cont_blk), altr);

            *curr = cont_blk;

            bb::Value::Phi(Box::new(cons), Box::new(altr))
        }
        ir::Expr::IfNotNull(expr, cons, altr) => {
            let val = ir_expr_to_bb(ctx, curr, continuation, expr);
            let cond = ctx.new_value();
            ctx.push(*curr, bb::Instruction::IsNull { val });

            let mut cons_blk = ctx.new_block();
            let mut altr_blk = ctx.new_block();
            let cont_blk = if let Some(cont) = continuation.take() {
                cont
            } else {
                ctx.new_block()
            };
            ctx.terminate(*curr, bb::Termination::Branch(cond, altr_blk, cons_blk));

            let cons = ir_expr_to_bb(ctx, &mut cons_blk, Some(cont_blk), cons);
            let altr = ir_expr_to_bb(ctx, &mut altr_blk, Some(cont_blk), altr);

            *curr = cont_blk;

            bb::Value::Phi(Box::new(cons), Box::new(altr))
        }
        ir::Expr::Seq(expr, expr1) => {
            let a = ir_expr_to_bb(ctx, curr, continuation, expr);
            assert_eq!(bb::Value::Unit, a);
            ir_expr_to_bb(ctx, curr, continuation, expr1)
        }
        ir::Expr::FieldGet(instance, _, offset) => {
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            let instr = bb::Instruction::FieldGet {
                recv,
                offset: *offset as u32,
            };
            ctx.push(*curr, instr);
            ctx.new_value()
        }
        ir::Expr::FieldSet(instance, _, offset, value) => {
            let val = ir_expr_to_bb(ctx, curr, continuation, value);
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            let instr = bb::Instruction::FieldSet {
                recv,
                val,
                offset: *offset as u32,
            };
            ctx.push(*curr, instr);
            bb::Value::Unit
        }
        ir::Expr::InstanceCall(instance, method_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            ctx.push(
                *curr,
                bb::Instruction::InstanceCall {
                    method: method_id.0 as u32,
                    recv,
                    args,
                },
            );
            if ctx.method_returns_void(method_id.0 as u32) {
                bb::Value::Unit
            } else {
                ctx.new_value()
            }
        }
        ir::Expr::ClassCall(class_id, method_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            ctx.push(
                *curr,
                bb::Instruction::StaticCall {
                    class: class_id.0 as u32,
                    method: method_id.0 as u32,
                    args,
                },
            );
            if ctx.method_returns_void(method_id.0 as u32) {
                bb::Value::Unit
            } else {
                ctx.new_value()
            }
        }
        ir::Expr::Instantiate(class_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            ctx.push(
                *curr,
                bb::Instruction::Instantiate {
                    class: class_id.0 as u32,
                    args,
                },
            );
            ctx.new_value()
        }
    };

    if let Some(cont) = continuation {
        ctx.terminate(*curr, bb::Termination::Jump(cont));
    }

    ret
}
