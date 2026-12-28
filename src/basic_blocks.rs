use crate::tree::{bb, ir};

#[derive(Debug)]
struct Ctx<'ctx> {
    strings: Vec<String>,
    blocks: Vec<bb::Block>,
    registers: Vec<()>,

    methods: &'ctx [ir::Method],
}

impl Ctx<'_> {
    // pub fn method_returns_void(&self, method: u32) -> bool {
    //     self.methods[method as usize].return_type.is_void()
    // }

    pub fn add(&mut self, block_id: bb::BlockId, instruction: bb::Instruction) -> bb::Ref {
        let block = &mut self.blocks[block_id.0];
        let ref_id = bb::Ref::Instruction(block.instructions.len() as u32);
        block.push(instruction);
        ref_id
    }

    pub fn terminate(&mut self, block_id: bb::BlockId, termination: bb::Termination) {
        self.blocks[block_id.0].terminate(termination);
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

pub fn ir_method_to_bb(methods: &[ir::Method], method: ir::Method) -> bb::Method {
    let mut ctx = Ctx {
        strings: vec![],
        blocks: vec![],
        registers: vec![],
        methods,
    };
    let mut method_blk = ctx.new_block();
    let main_block = method_blk;

    let dst = ir_expr_to_bb(&mut ctx, &mut method_blk, None, &method.body);

    if matches!(dst, bb::Ref::Unit) {
        ctx.blocks[method_blk.0].terminate(bb::Termination::ReturnVoid);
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
) -> bb::Ref {
    let ret = match e {
        ir::Expr::Variable(local) => ctx.add(
            *curr,
            bb::Instruction::Load {
                local: bb::Local(local.0),
            },
        ),
        ir::Expr::Constant(constant) => match constant {
            ir::Constant::Null => bb::Ref::Null,
            ir::Constant::Int(0) => bb::Ref::IntZero,
            ir::Constant::Int(1) => bb::Ref::IntOne,
            ir::Constant::Int(i) => ctx.add(
                *curr,
                bb::Instruction::Constant {
                    src: bb::Constant::Int(*i),
                },
            ),
            ir::Constant::Bool(true) => bb::Ref::IntOne,
            ir::Constant::Bool(false) => bb::Ref::IntZero,
            ir::Constant::Str(s) => {
                let s = ctx.push_string(s.clone());
                ctx.add(
                    *curr,
                    bb::Instruction::Constant {
                        src: bb::Constant::String(s),
                    },
                )
            }
        },
        // ir::Expr::SelfRef => bb::Ref::SelfRef,
        ir::Expr::Let(local, expr) => {
            let src = ir_expr_to_bb(ctx, curr, continuation, expr);
            ctx.add(
                *curr,
                bb::Instruction::Store {
                    local: bb::Local(local.0),
                    src,
                },
            )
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

            let _cons = ir_expr_to_bb(ctx, &mut cons_blk, Some(cont_blk), cons);
            let _altr = ir_expr_to_bb(ctx, &mut altr_blk, Some(cont_blk), altr);

            *curr = cont_blk;

            // ctx.add(*curr, bb::Instruction::RunTerminate)
            // bb::Ref::Unit
            bb::Ref::Phi { cons_blk, altr_blk }
        }
        ir::Expr::IfNotNull(expr, cons, altr) => {
            let val = ir_expr_to_bb(ctx, curr, continuation, expr);

            let cond = ctx.add(*curr, bb::Instruction::IsNull { src: val });

            let mut cons_blk = ctx.new_block();
            let mut altr_blk = ctx.new_block();
            let cont_blk = if let Some(cont) = continuation.take() {
                cont
            } else {
                ctx.new_block()
            };
            ctx.terminate(*curr, bb::Termination::Branch(cond, altr_blk, cons_blk));

            let _cons = ir_expr_to_bb(ctx, &mut cons_blk, Some(cont_blk), cons);
            let _altr = ir_expr_to_bb(ctx, &mut altr_blk, Some(cont_blk), altr);

            *curr = cont_blk;

            // ctx.add(*curr, bb::Instruction::RunTerminate)
            // bb::Ref::Unit
            bb::Ref::Phi { cons_blk, altr_blk }
        }
        ir::Expr::Seq(expr, expr1) => {
            ir_expr_to_bb(ctx, curr, continuation, expr);
            ir_expr_to_bb(ctx, curr, continuation, expr1)
        }
        ir::Expr::FieldGet(instance, _, offset) => {
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            ctx.add(
                *curr,
                bb::Instruction::FieldGet {
                    recv,
                    offset: *offset,
                },
            )
        }
        ir::Expr::FieldSet(instance, _, offset, value) => {
            let val = ir_expr_to_bb(ctx, curr, continuation, value);
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            ctx.add(
                *curr,
                bb::Instruction::FieldSet {
                    recv,
                    val,
                    offset: *offset,
                },
            );
            bb::Ref::Unit
        }
        ir::Expr::InstanceCall(instance, method_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            let recv = ir_expr_to_bb(ctx, curr, continuation, instance);
            ctx.add(
                *curr,
                bb::Instruction::InstanceCall {
                    method: method_id.0,
                    recv,
                    args,
                },
            )
        }
        ir::Expr::ClassCall(class_id, method_id, exprs) => {
            let args = exprs
                .iter()
                .map(|e| ir_expr_to_bb(ctx, curr, continuation, e))
                .collect();
            ctx.add(
                *curr,
                bb::Instruction::StaticCall {
                    class: class_id.0,
                    method: method_id.0,
                    args,
                },
            )
        }
        ir::Expr::Instantiate(class_id, exprs) => {
            let class = ctx.add(
                *curr,
                bb::Instruction::Alloc {
                    class: class_id.0,
                    size: exprs.len() as u32,
                },
            );

            for (i, e) in exprs.iter().enumerate() {
                let val = ir_expr_to_bb(ctx, curr, continuation, e);
                ctx.add(
                    *curr,
                    bb::Instruction::FieldSet {
                        recv: class.clone(),
                        val,
                        offset: i as u32,
                    },
                );
            }

            class
        }
        ir::Expr::Err(expr) => bb::Ref::Unit,
        ir::Expr::UnwrapErr(expr) => bb::Ref::Unit,
        ir::Expr::UnwrapNull(expr) => bb::Ref::Unit,
    };

    if let Some(cont) = continuation {
        if matches!(ret, bb::Ref::Unit) {
            ctx.terminate(*curr, bb::Termination::Jump(cont));
        } else {
            ctx.terminate(*curr, bb::Termination::JumpWith(cont, ret.clone()));
        }
    } else {
        ctx.terminate(*curr, bb::Termination::Return(ret.clone()));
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
                bb::Termination::Jump(block_id) | bb::Termination::JumpWith(block_id, _) => {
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

// fn is_block_tail_call(method: &bb::Method, block: &bb::Block) -> bool {
//     let last = block.instructions.last().unwrap();

//     let ret = match &block.termination {
//         bb::Termination::Jump(..) | bb::Termination::Branch(..) => {
//             return false;
//         }
//         bb::Termination::ReturnVoid => None,
//         bb::Termination::Return(ret) => Some(ret),
//     };

//     match last {
//         bb::Instruction::StaticCall {
//             class: class_ref,
//             method: method_ref,
//             args: _,
//         } => match ret {
//             None => *class_ref == method.receiver.0 && *method_ref == method.id.0,
//             Some(ret) => *class_ref == method.receiver.0 && *method_ref == method.id.0,
//         },

//         bb::Instruction::InstanceCall {
//             method: method_ref,
//             recv: _,
//             args,
//         } => match ret {
//             None => *method_ref == method.receiver.0,
//             Some(ret) => *method_ref == method.receiver.0,
//         },

//         _ => false,
//     }
// }
