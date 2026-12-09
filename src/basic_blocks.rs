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
        self.methods[&ir::MethodId(method)].return_type.is_void()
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
        bb::Value::Ref(id as u32)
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

    let dst = ir_expr_to_bb(&mut ctx, &mut method_blk, None, &method.body);

    if !matches!(dst, bb::Value::Unit) {
        ctx.blocks[method_blk.0].terminate(bb::Termination::Return(dst));
    }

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
            let dst = ctx.new_value();
            ctx.push(
                *curr,
                bb::Instruction::Load {
                    dst: dst.clone(),
                    local: bb::Local(local.0),
                },
            );
            dst
        }
        ir::Expr::Constant(constant) => {
            let src = match constant {
                ir::Constant::Null => bb::Constant::Null,
                ir::Constant::Int(i) => bb::Constant::Int(*i),
                ir::Constant::Bool(true) => bb::Constant::Int(1),
                ir::Constant::Bool(false) => bb::Constant::Int(0),
                ir::Constant::Str(s) => bb::Constant::String(ctx.push_string(s.clone())),
            };
            let dst = ctx.new_value();
            ctx.push(
                *curr,
                bb::Instruction::Constant {
                    dst: dst.clone(),
                    src,
                },
            );
            dst
        }
        ir::Expr::SelfRef => {
            let dst = ctx.new_value();
            ctx.push(
                *curr,
                bb::Instruction::Constant {
                    dst: dst.clone(),
                    src: bb::Constant::SelfRef,
                },
            );
            dst
        }
        ir::Expr::Let(local, expr) => {
            let instr = bb::Instruction::Store {
                local: bb::Local(local.0),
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
            ctx.push(
                *curr,
                bb::Instruction::IsNull {
                    dst: cond.clone(),
                    src: val,
                },
            );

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
            let bb::Value::Unit = ir_expr_to_bb(ctx, curr, continuation, expr) else {
                unreachable!()
            };
            ir_expr_to_bb(ctx, curr, continuation, expr1)
        }
        ir::Expr::FieldGet(instance, _, offset) => {
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            let dst = ctx.new_value();
            let instr = bb::Instruction::FieldGet {
                dst: dst.clone(),
                recv,
                offset: *offset,
            };
            ctx.push(*curr, instr);
            dst
        }
        ir::Expr::FieldSet(instance, _, offset, value) => {
            let val = ir_expr_to_bb(ctx, curr, continuation, value);
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            let instr = bb::Instruction::FieldSet {
                recv,
                val,
                offset: *offset,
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
            let dst = if ctx.method_returns_void(method_id.0) {
                bb::Value::Unit
            } else {
                ctx.new_value()
            };
            ctx.push(
                *curr,
                bb::Instruction::InstanceCall {
                    dst: dst.clone(),
                    method: method_id.0,
                    recv,
                    args,
                },
            );
            dst
        }
        ir::Expr::ClassCall(class_id, method_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            let dst = if ctx.method_returns_void(method_id.0) {
                bb::Value::Unit
            } else {
                ctx.new_value()
            };
            ctx.push(
                *curr,
                bb::Instruction::StaticCall {
                    dst: dst.clone(),
                    class: class_id.0,
                    method: method_id.0,
                    args,
                },
            );
            dst
        }
        ir::Expr::Instantiate(class_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            let dst = ctx.new_value();
            ctx.push(
                *curr,
                bb::Instruction::Instantiate {
                    dst: dst.clone(),
                    class: class_id.0,
                    args,
                },
            );
            dst
        }
    };

    if let Some(cont) = continuation {
        ctx.terminate(*curr, bb::Termination::Jump(cont));
    }

    ret
}

fn method_leafs(method: &bb::Method) -> Vec<&bb::Block> {
    fn find_leafs<'a>(
        curr: &'a bb::Block,
        blocks: &'a [bb::Block],
        producer: &mut Vec<&'a bb::Block>,
    ) {
        let mut to_jump = std::collections::VecDeque::from([curr]);

        while let Some(curr) = to_jump.pop_front() {
            match &curr.termination {
                bb::Termination::Jump(block_id) => {
                    to_jump.push_back(&blocks[block_id.0]);
                }
                bb::Termination::Branch(_, blk1, blk2) => {
                    to_jump.push_back(&blocks[blk1.0]);
                    to_jump.push_back(&blocks[blk2.0])
                }
                bb::Termination::ReturnVoid | bb::Termination::Return(..) => producer.push(curr),
            }
        }
    }

    let entry = &method.blocks[method.main_block.0];
    let mut blocks = vec![];

    find_leafs(entry, &method.blocks, &mut blocks);

    blocks
}

// tail call should also work when calling
fn is_block_tail_call(method: &bb::Method, block: &bb::Block) -> bool {
    let last = block.instructions.last().unwrap();

    let ret = match &block.termination {
        bb::Termination::Jump(..) | bb::Termination::Branch(..) => {
            return false;
        }
        bb::Termination::ReturnVoid => None,
        bb::Termination::Return(ret) => Some(ret),
    };

    match last {
        bb::Instruction::StaticCall {
            dst,
            class: class_ref,
            method: method_ref,
            args: _,
        } => match (dst, ret) {
            (bb::Value::Unit, None) => {
                *class_ref == method.receiver.0 && *method_ref == method.id.0
            }
            (dst, Some(ret)) => {
                *class_ref == method.receiver.0 && *method_ref == method.id.0 && ret == dst
            }
            (_, None) => unreachable!(),
        },

        bb::Instruction::InstanceCall {
            dst,
            method: method_ref,
            recv: _,
            args,
        } => match (dst, ret) {
            (bb::Value::Unit, None) => *method_ref == method.receiver.0,
            (dst, Some(ret)) => *method_ref == method.receiver.0 && dst == ret,
            (_, None) => unreachable!(),
        },

        _ => false,
    }
}
