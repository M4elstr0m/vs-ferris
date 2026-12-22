// SPDX-License-Identifier: MPL-2.0
// Copyright (c) 2026 M4elstr0m

use wasmparser::{MemArg, Operator, ValType};

use ValType::{F32, F64, I32, I64};

pub struct Numeric {
    pub inputs: &'static [ValType],
    pub output: ValType,
    pub template: &'static str,
}

pub struct Load {
    pub offset: u64,
    pub output: ValType,
    pub template: &'static str,
}

pub struct Store {
    pub offset: u64,
    pub method: &'static str,
    pub cast: &'static str,
}

fn numeric_of(
    inputs: &'static [ValType],
    output: ValType,
    template: &'static str,
) -> Option<Numeric> {
    Some(Numeric {
        inputs,
        output,
        template,
    })
}

#[rustfmt::skip]
pub fn numeric(op: &Operator<'_>) -> Option<Numeric> {
    use Operator as O;
    let n = numeric_of;
    match op {
        O::I32Eqz => n(&[I32], I32, "({a} == 0 ? 1 : 0)"),
        O::I32Eq => n(&[I32, I32], I32, "({a} == {b} ? 1 : 0)"),
        O::I32Ne => n(&[I32, I32], I32, "({a} != {b} ? 1 : 0)"),
        O::I32LtS => n(&[I32, I32], I32, "({a} < {b} ? 1 : 0)"),
        O::I32LtU => n(&[I32, I32], I32, "((uint){a} < (uint){b} ? 1 : 0)"),
        O::I32GtS => n(&[I32, I32], I32, "({a} > {b} ? 1 : 0)"),
        O::I32GtU => n(&[I32, I32], I32, "((uint){a} > (uint){b} ? 1 : 0)"),
        O::I32LeS => n(&[I32, I32], I32, "({a} <= {b} ? 1 : 0)"),
        O::I32LeU => n(&[I32, I32], I32, "((uint){a} <= (uint){b} ? 1 : 0)"),
        O::I32GeS => n(&[I32, I32], I32, "({a} >= {b} ? 1 : 0)"),
        O::I32GeU => n(&[I32, I32], I32, "((uint){a} >= (uint){b} ? 1 : 0)"),
        O::I64Eqz => n(&[I64], I32, "({a} == 0 ? 1 : 0)"),
        O::I64Eq => n(&[I64, I64], I32, "({a} == {b} ? 1 : 0)"),
        O::I64Ne => n(&[I64, I64], I32, "({a} != {b} ? 1 : 0)"),
        O::I64LtS => n(&[I64, I64], I32, "({a} < {b} ? 1 : 0)"),
        O::I64LtU => n(&[I64, I64], I32, "((ulong){a} < (ulong){b} ? 1 : 0)"),
        O::I64GtS => n(&[I64, I64], I32, "({a} > {b} ? 1 : 0)"),
        O::I64GtU => n(&[I64, I64], I32, "((ulong){a} > (ulong){b} ? 1 : 0)"),
        O::I64LeS => n(&[I64, I64], I32, "({a} <= {b} ? 1 : 0)"),
        O::I64LeU => n(&[I64, I64], I32, "((ulong){a} <= (ulong){b} ? 1 : 0)"),
        O::I64GeS => n(&[I64, I64], I32, "({a} >= {b} ? 1 : 0)"),
        O::I64GeU => n(&[I64, I64], I32, "((ulong){a} >= (ulong){b} ? 1 : 0)"),
        O::F32Eq => n(&[F32, F32], I32, "({a} == {b} ? 1 : 0)"),
        O::F32Ne => n(&[F32, F32], I32, "({a} != {b} ? 1 : 0)"),
        O::F32Lt => n(&[F32, F32], I32, "({a} < {b} ? 1 : 0)"),
        O::F32Gt => n(&[F32, F32], I32, "({a} > {b} ? 1 : 0)"),
        O::F32Le => n(&[F32, F32], I32, "({a} <= {b} ? 1 : 0)"),
        O::F32Ge => n(&[F32, F32], I32, "({a} >= {b} ? 1 : 0)"),
        O::F64Eq => n(&[F64, F64], I32, "({a} == {b} ? 1 : 0)"),
        O::F64Ne => n(&[F64, F64], I32, "({a} != {b} ? 1 : 0)"),
        O::F64Lt => n(&[F64, F64], I32, "({a} < {b} ? 1 : 0)"),
        O::F64Gt => n(&[F64, F64], I32, "({a} > {b} ? 1 : 0)"),
        O::F64Le => n(&[F64, F64], I32, "({a} <= {b} ? 1 : 0)"),
        O::F64Ge => n(&[F64, F64], I32, "({a} >= {b} ? 1 : 0)"),

        O::I32Clz => n(&[I32], I32, "BitOperations.LeadingZeroCount((uint){a})"),
        O::I32Ctz => n(&[I32], I32, "BitOperations.TrailingZeroCount((uint){a})"),
        O::I32Popcnt => n(&[I32], I32, "BitOperations.PopCount((uint){a})"),
        O::I32Add => n(&[I32, I32], I32, "{a} + {b}"),
        O::I32Sub => n(&[I32, I32], I32, "{a} - {b}"),
        O::I32Mul => n(&[I32, I32], I32, "{a} * {b}"),
        O::I32DivS => n(&[I32, I32], I32, "{a} / {b}"),
        O::I32DivU => n(&[I32, I32], I32, "(int)((uint){a} / (uint){b})"),
        O::I32RemS => n(&[I32, I32], I32, "RemS({a}, {b})"),
        O::I32RemU => n(&[I32, I32], I32, "(int)((uint){a} % (uint){b})"),
        O::I32And => n(&[I32, I32], I32, "{a} & {b}"),
        O::I32Or => n(&[I32, I32], I32, "{a} | {b}"),
        O::I32Xor => n(&[I32, I32], I32, "{a} ^ {b}"),
        O::I32Shl => n(&[I32, I32], I32, "{a} << {b}"),
        O::I32ShrS => n(&[I32, I32], I32, "{a} >> {b}"),
        O::I32ShrU => n(&[I32, I32], I32, "{a} >>> {b}"),
        O::I32Rotl => n(&[I32, I32], I32, "(int)BitOperations.RotateLeft((uint){a}, {b})"),
        O::I32Rotr => n(&[I32, I32], I32, "(int)BitOperations.RotateRight((uint){a}, {b})"),

        O::I64Clz => n(&[I64], I64, "(long)BitOperations.LeadingZeroCount((ulong){a})"),
        O::I64Ctz => n(&[I64], I64, "(long)BitOperations.TrailingZeroCount((ulong){a})"),
        O::I64Popcnt => n(&[I64], I64, "(long)BitOperations.PopCount((ulong){a})"),
        O::I64Add => n(&[I64, I64], I64, "{a} + {b}"),
        O::I64Sub => n(&[I64, I64], I64, "{a} - {b}"),
        O::I64Mul => n(&[I64, I64], I64, "{a} * {b}"),
        O::I64DivS => n(&[I64, I64], I64, "{a} / {b}"),
        O::I64DivU => n(&[I64, I64], I64, "(long)((ulong){a} / (ulong){b})"),
        O::I64RemS => n(&[I64, I64], I64, "RemS({a}, {b})"),
        O::I64RemU => n(&[I64, I64], I64, "(long)((ulong){a} % (ulong){b})"),
        O::I64And => n(&[I64, I64], I64, "{a} & {b}"),
        O::I64Or => n(&[I64, I64], I64, "{a} | {b}"),
        O::I64Xor => n(&[I64, I64], I64, "{a} ^ {b}"),
        O::I64Shl => n(&[I64, I64], I64, "{a} << (int){b}"),
        O::I64ShrS => n(&[I64, I64], I64, "{a} >> (int){b}"),
        O::I64ShrU => n(&[I64, I64], I64, "{a} >>> (int){b}"),
        O::I64Rotl => n(&[I64, I64], I64, "(long)BitOperations.RotateLeft((ulong){a}, (int){b})"),
        O::I64Rotr => n(&[I64, I64], I64, "(long)BitOperations.RotateRight((ulong){a}, (int){b})"),

        O::F32Abs => n(&[F32], F32, "MathF.Abs({a})"),
        O::F32Neg => n(&[F32], F32, "-{a}"),
        O::F32Ceil => n(&[F32], F32, "MathF.Ceiling({a})"),
        O::F32Floor => n(&[F32], F32, "MathF.Floor({a})"),
        O::F32Trunc => n(&[F32], F32, "MathF.Truncate({a})"),
        O::F32Nearest => n(&[F32], F32, "MathF.Round({a}, MidpointRounding.ToEven)"),
        O::F32Sqrt => n(&[F32], F32, "MathF.Sqrt({a})"),
        O::F32Add => n(&[F32, F32], F32, "{a} + {b}"),
        O::F32Sub => n(&[F32, F32], F32, "{a} - {b}"),
        O::F32Mul => n(&[F32, F32], F32, "{a} * {b}"),
        O::F32Div => n(&[F32, F32], F32, "{a} / {b}"),
        O::F32Min => n(&[F32, F32], F32, "MathF.Min({a}, {b})"),
        O::F32Max => n(&[F32, F32], F32, "MathF.Max({a}, {b})"),
        O::F32Copysign => n(&[F32, F32], F32, "MathF.CopySign({a}, {b})"),
        O::F64Abs => n(&[F64], F64, "Math.Abs({a})"),
        O::F64Neg => n(&[F64], F64, "-{a}"),
        O::F64Ceil => n(&[F64], F64, "Math.Ceiling({a})"),
        O::F64Floor => n(&[F64], F64, "Math.Floor({a})"),
        O::F64Trunc => n(&[F64], F64, "Math.Truncate({a})"),
        O::F64Nearest => n(&[F64], F64, "Math.Round({a}, MidpointRounding.ToEven)"),
        O::F64Sqrt => n(&[F64], F64, "Math.Sqrt({a})"),
        O::F64Add => n(&[F64, F64], F64, "{a} + {b}"),
        O::F64Sub => n(&[F64, F64], F64, "{a} - {b}"),
        O::F64Mul => n(&[F64, F64], F64, "{a} * {b}"),
        O::F64Div => n(&[F64, F64], F64, "{a} / {b}"),
        O::F64Min => n(&[F64, F64], F64, "Math.Min({a}, {b})"),
        O::F64Max => n(&[F64, F64], F64, "Math.Max({a}, {b})"),
        O::F64Copysign => n(&[F64, F64], F64, "Math.CopySign({a}, {b})"),

        O::I32WrapI64 => n(&[I64], I32, "(int){a}"),
        O::I32TruncF32S => n(&[F32], I32, "TruncI32S({a})"),
        O::I32TruncF32U => n(&[F32], I32, "TruncI32U({a})"),
        O::I32TruncF64S => n(&[F64], I32, "TruncI32S({a})"),
        O::I32TruncF64U => n(&[F64], I32, "TruncI32U({a})"),
        O::I64ExtendI32S => n(&[I32], I64, "(long){a}"),
        O::I64ExtendI32U => n(&[I32], I64, "(long)(uint){a}"),
        O::I64TruncF32S => n(&[F32], I64, "TruncI64S({a})"),
        O::I64TruncF32U => n(&[F32], I64, "TruncI64U({a})"),
        O::I64TruncF64S => n(&[F64], I64, "TruncI64S({a})"),
        O::I64TruncF64U => n(&[F64], I64, "TruncI64U({a})"),
        O::F32ConvertI32S => n(&[I32], F32, "(float){a}"),
        O::F32ConvertI32U => n(&[I32], F32, "(float)(uint){a}"),
        O::F32ConvertI64S => n(&[I64], F32, "(float){a}"),
        O::F32ConvertI64U => n(&[I64], F32, "(float)(ulong){a}"),
        O::F32DemoteF64 => n(&[F64], F32, "(float){a}"),
        O::F64ConvertI32S => n(&[I32], F64, "(double){a}"),
        O::F64ConvertI32U => n(&[I32], F64, "(double)(uint){a}"),
        O::F64ConvertI64S => n(&[I64], F64, "(double){a}"),
        O::F64ConvertI64U => n(&[I64], F64, "(double)(ulong){a}"),
        O::F64PromoteF32 => n(&[F32], F64, "(double){a}"),
        O::I32ReinterpretF32 => n(&[F32], I32, "BitConverter.SingleToInt32Bits({a})"),
        O::I64ReinterpretF64 => n(&[F64], I64, "BitConverter.DoubleToInt64Bits({a})"),
        O::F32ReinterpretI32 => n(&[I32], F32, "BitConverter.Int32BitsToSingle({a})"),
        O::F64ReinterpretI64 => n(&[I64], F64, "BitConverter.Int64BitsToDouble({a})"),
        O::I32Extend8S => n(&[I32], I32, "(int)(sbyte){a}"),
        O::I32Extend16S => n(&[I32], I32, "(int)(short){a}"),
        O::I64Extend8S => n(&[I64], I64, "(long)(sbyte){a}"),
        O::I64Extend16S => n(&[I64], I64, "(long)(short){a}"),
        O::I64Extend32S => n(&[I64], I64, "(long)(int){a}"),
        O::I32TruncSatF32S => n(&[F32], I32, "(int){a}"),
        O::I32TruncSatF32U => n(&[F32], I32, "(int)(uint){a}"),
        O::I32TruncSatF64S => n(&[F64], I32, "(int){a}"),
        O::I32TruncSatF64U => n(&[F64], I32, "(int)(uint){a}"),
        O::I64TruncSatF32S => n(&[F32], I64, "(long){a}"),
        O::I64TruncSatF32U => n(&[F32], I64, "(long)(ulong){a}"),
        O::I64TruncSatF64S => n(&[F64], I64, "(long){a}"),
        O::I64TruncSatF64U => n(&[F64], I64, "(long)(ulong){a}"),
        _ => None,
    }
}

fn load_of(memarg: &MemArg, output: ValType, template: &'static str) -> Option<Load> {
    Some(Load {
        offset: memarg.offset,
        output,
        template,
    })
}

#[rustfmt::skip]
pub fn load(op: &Operator<'_>) -> Option<Load> {
    use Operator as O;
    let l = load_of;
    match op {
        O::I32Load { memarg } => l(memarg, I32, "LoadI32({a})"),
        O::I64Load { memarg } => l(memarg, I64, "LoadI64({a})"),
        O::F32Load { memarg } => l(memarg, F32, "LoadF32({a})"),
        O::F64Load { memarg } => l(memarg, F64, "LoadF64({a})"),
        O::I32Load8S { memarg } => l(memarg, I32, "(int)(sbyte)Load8({a})"),
        O::I32Load8U { memarg } => l(memarg, I32, "(int)Load8({a})"),
        O::I32Load16S { memarg } => l(memarg, I32, "(int)(short)LoadI16({a})"),
        O::I32Load16U { memarg } => l(memarg, I32, "(int)(ushort)LoadI16({a})"),
        O::I64Load8S { memarg } => l(memarg, I64, "(long)(sbyte)Load8({a})"),
        O::I64Load8U { memarg } => l(memarg, I64, "(long)Load8({a})"),
        O::I64Load16S { memarg } => l(memarg, I64, "(long)(short)LoadI16({a})"),
        O::I64Load16U { memarg } => l(memarg, I64, "(long)(ushort)LoadI16({a})"),
        O::I64Load32S { memarg } => l(memarg, I64, "(long)LoadI32({a})"),
        O::I64Load32U { memarg } => l(memarg, I64, "(long)(uint)LoadI32({a})"),
        _ => None,
    }
}

fn store_of(memarg: &MemArg, method: &'static str, cast: &'static str) -> Option<Store> {
    Some(Store {
        offset: memarg.offset,
        method,
        cast,
    })
}

pub fn store(op: &Operator<'_>) -> Option<Store> {
    use Operator as O;
    let s = store_of;
    match op {
        O::I32Store { memarg } => s(memarg, "StoreI32", ""),
        O::I64Store { memarg } => s(memarg, "StoreI64", ""),
        O::F32Store { memarg } => s(memarg, "StoreF32", ""),
        O::F64Store { memarg } => s(memarg, "StoreF64", ""),
        O::I32Store8 { memarg } | O::I64Store8 { memarg } => s(memarg, "Store8", "(byte)"),
        O::I32Store16 { memarg } | O::I64Store16 { memarg } => s(memarg, "StoreI16", "(short)"),
        O::I64Store32 { memarg } => s(memarg, "StoreI32", "(int)"),
        _ => None,
    }
}
