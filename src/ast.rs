use std::ops::Range;

#[derive(Debug, Default)]
pub(crate) struct Program {
    pub(crate) statements: Vec<Stmt>,
    expressions: Vec<Expr>,
}

impl Program {
    pub(crate) fn push_expression(&mut self, expression: Expr) -> ExprId {
        let id = ExprId(self.expressions.len());
        self.expressions.push(expression);
        id
    }

    pub(crate) fn expression(&self, id: ExprId) -> &Expr {
        &self.expressions[id.0]
    }

    pub(crate) fn set_expression_span(&mut self, id: ExprId, span: Range<usize>) {
        self.expressions[id.0].span = span;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ExprId(usize);

#[derive(Debug, PartialEq)]
pub(crate) struct Identifier {
    pub(crate) name: String,
    pub(crate) span: Range<usize>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Stmt {
    Let { name: Identifier, value: ExprId },
    Print(ExprId),
    Expr(ExprId),
}

#[derive(Debug, PartialEq)]
pub(crate) struct Expr {
    pub(crate) kind: ExprKind,
    pub(crate) span: Range<usize>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum ExprKind {
    Number(f64),
    Variable(Identifier),
    Unary {
        operator: UnaryOp,
        operand: ExprId,
    },
    Binary {
        operator: BinaryOp,
        left: ExprId,
        right: ExprId,
    },
    Call {
        name: Identifier,
        arguments: Vec<ExprId>,
    },
}

#[derive(Debug, PartialEq)]
pub(crate) enum UnaryOp {
    Plus,
    Minus,
}

#[derive(Debug, PartialEq)]
pub(crate) enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
}
