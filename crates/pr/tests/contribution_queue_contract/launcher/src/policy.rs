#![allow(unexpected_cfgs)]
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {

fn equal(a:&str,b:&str)->(same:bool)
    ensures same==(a@==b@),
{ a.to_string()==b.to_string() }

pub fn mock_mode(first:&str)->(mock:bool)
    ensures mock==(first@=="--mock-gh"@),
{ equal(first,"--mock-gh") }

#[derive(Clone, Copy)]
pub enum CommandArgument<T> {
    Text(&'static str),
    Value(T),
}

#[derive(Clone, Copy)]
pub enum StderrChannel {
    Capture,
    Inherit,
}

pub enum MockArgument<'a, R> {
    Receipt(&'a R),
    ForwardFrom(usize),
}

pub open spec fn command_prefix<T>(verifier: T) -> Seq<CommandArgument<T>> {
    seq![CommandArgument::Value(verifier), CommandArgument::Text("verify-contribution-queue")]
}

pub open spec fn command_suffix<T>(fixture: T, product: Option<T>) -> Seq<CommandArgument<T>> {
    match product {
        Some(product) => seq![
            CommandArgument::Text("--python-errors"),
            CommandArgument::Text("--historical"),
            CommandArgument::Value(fixture),
            CommandArgument::Value(product),
        ],
        None => seq![CommandArgument::Text("--mock-gh")],
    }
}

pub open spec fn stderr_channel<T>(product: Option<T>) -> StderrChannel {
    if product is Some { StderrChannel::Capture } else { StderrChannel::Inherit }
}

#[verifier::prophetic]
pub open spec fn tail_result<T, S, R, E, M: Fn(S, MockArgument<'_, R>) -> Result<S, E>>(
    product: Option<T>, list: S, path: &R, mock_tail: M, result: Result<S, E>,
) -> bool {
    if product is Some {
        result == Ok(list)
    } else {
        exists|receipt: Result<S, E>|
            #[trigger] mock_tail.ensures((list, MockArgument::Receipt(path)), receipt)
            && match receipt {
                Err(error) => result == Err(error),
                Ok(ready) => mock_tail.ensures((ready, MockArgument::ForwardFrom(2)), result),
            }
    }
}

#[verifier::prophetic]
pub open spec fn argument_result<T, S, E, F: Fn(S, CommandArgument<T>) -> Result<S, E>>(
    list: S, arguments: Seq<CommandArgument<T>>, i: int, append: F, result: Result<S, E>,
) -> bool
    decreases arguments.len() - i,
{
    if 0 <= i < arguments.len() {
        exists|step: Result<S, E>| #[trigger] append.ensures((list, arguments[i]), step)
            && match step {
                Err(error) => result == Err(error),
                Ok(next) => argument_result(next, arguments, i + 1, append, result),
            }
    } else {
        result == Ok(list)
    }
}

fn append_arguments<T: Copy, S, E, F: Fn(S, CommandArgument<T>) -> Result<S, E> + Copy>(
    list: S, arguments: &[CommandArgument<T>], i: usize, append: F,
) -> (result: Result<S, E>)
    requires
        i <= arguments.len(),
        forall|state: S, arg: CommandArgument<T>| append.requires((state, arg)),
    ensures argument_result(list, arguments@, i as int, append, result),
    decreases arguments.len() - i,
{
    if i == arguments.len() {
        return Ok(list);
    }
    let arg = arguments[i];
    let ghost before = list;
    let step = append(list, arg);
    assert(append.ensures((before, arguments@[i as int]), step));
    match step {
        Ok(next) => append_arguments(next, arguments, i + 1, append),
        Err(error) => Err(error),
    }
}

/// Build the existing list in order. The receipt path is resolved after the
/// shared prefix and is passed unchanged to the mock adapter and the caller.
pub fn launch_command<T: Copy, S, R, O, E, A, P, M, L>(
    list: S, verifier: T, fixture: T, product: Option<T>,
    append: A, receipt_path: P, mock_tail: M, run: L,
) -> (result: Result<(O, R, StderrChannel), E>)
    where A: Fn(S, CommandArgument<T>) -> Result<S, E> + Copy,
          P: FnOnce(&'static str) -> Result<R, E>,
          M: Fn(S, MockArgument<'_, R>) -> Result<S, E>,
          L: FnOnce(S, StderrChannel) -> Result<O, E>,
    requires
        forall|state: S, arg: CommandArgument<T>| append.requires((state, arg)),
        forall|prefixed: S| #[trigger] argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed))
            ==> receipt_path.requires(("exception.json",)),
        forall|prefixed: S, path: R, suffixed: S|
            #![trigger argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed)),
                       receipt_path.ensures(("exception.json",), Ok(path)),
                       argument_result(prefixed, command_suffix(fixture, product), 0, append, Ok(suffixed))]
            argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed))
            && receipt_path.ensures(("exception.json",), Ok(path))
            && argument_result(prefixed, command_suffix(fixture, product), 0, append, Ok(suffixed))
            && product is None ==> mock_tail.requires((suffixed, MockArgument::Receipt(&path))),
        forall|prefixed: S, path: R, suffixed: S, with_receipt: S|
            #![trigger argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed)),
                       receipt_path.ensures(("exception.json",), Ok(path)),
                       argument_result(prefixed, command_suffix(fixture, product), 0, append, Ok(suffixed)),
                       mock_tail.ensures((suffixed, MockArgument::Receipt(&path)), Ok(with_receipt))]
            argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed))
            && receipt_path.ensures(("exception.json",), Ok(path))
            && argument_result(prefixed, command_suffix(fixture, product), 0, append, Ok(suffixed))
            && product is None
            && mock_tail.ensures((suffixed, MockArgument::Receipt(&path)), Ok(with_receipt))
            ==> mock_tail.requires((with_receipt, MockArgument::ForwardFrom(2))),
        forall|prefixed: S, path: R, suffixed: S, ready: S|
            #![trigger argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed)),
                       receipt_path.ensures(("exception.json",), Ok(path)),
                       argument_result(prefixed, command_suffix(fixture, product), 0, append, Ok(suffixed)),
                       tail_result(product, suffixed, &path, mock_tail, Ok(ready))]
            argument_result(list, command_prefix(verifier), 0, append, Ok(prefixed))
            && receipt_path.ensures(("exception.json",), Ok(path))
            && argument_result(prefixed, command_suffix(fixture, product), 0, append, Ok(suffixed))
            && tail_result(product, suffixed, &path, mock_tail, Ok(ready))
            ==> run.requires((ready, stderr_channel(product))),
    ensures
        exists|prefix: Result<S, E>| #[trigger] argument_result(list, command_prefix(verifier), 0, append, prefix)
        && match prefix {
            Err(error) => result == Err(error),
            Ok(prefixed) => exists|path: Result<R, E>| #[trigger] receipt_path.ensures(("exception.json",), path)
                && match path {
                    Err(error) => result == Err(error),
                    Ok(path) => exists|suffix: Result<S, E>|
                        #[trigger] argument_result(prefixed, command_suffix(fixture, product), 0, append, suffix)
                        && match suffix {
                            Err(error) => result == Err(error),
                            Ok(suffixed) => exists|tail: Result<S, E>|
                                #[trigger] tail_result(product, suffixed, &path, mock_tail, tail)
                                && match tail {
                                    Err(error) => result == Err(error),
                                    Ok(ready) => exists|output: Result<O, E>|
                                        #[trigger] run.ensures((ready, stderr_channel(product)), output)
                                        && result == match output {
                                            Ok(output) => Ok((output, path, stderr_channel(product))),
                                            Err(error) => Err(error),
                                        },
                                },
                        },
                },
        },
{
    use CommandArgument::{Text, Value};
    let ghost start = list;
    let prefix = append_arguments(list, &[Value(verifier), Text("verify-contribution-queue")], 0, append);
    assert(argument_result(start, command_prefix(verifier), 0, append, prefix));
    let list = match prefix {
        Ok(list) => list,
        Err(error) => return Err(error),
    };
    let path = receipt_path("exception.json");
    assert(receipt_path.ensures(("exception.json",), path));
    let receipt = match path {
        Ok(receipt) => receipt,
        Err(error) => return Err(error),
    };
    let ghost prefixed = list;
    let (suffix, channel) = match product {
        Some(product) => {
            let args: &[CommandArgument<T>] = &[
                Text("--python-errors"), Text("--historical"), Value(fixture), Value(product),
            ];
            assert(args@ =~= command_suffix(fixture, Some(product)));
            let suffix = append_arguments(list, args, 0, append);
            assert(argument_result(prefixed, command_suffix(fixture, Some(product)), 0, append, suffix));
            (suffix, StderrChannel::Capture)
        },
        None => {
            let args: &[CommandArgument<T>] = &[Text("--mock-gh")];
            assert(args@ =~= command_suffix(fixture, None));
            let suffix = append_arguments(list, args, 0, append);
            assert(argument_result(prefixed, command_suffix(fixture, None), 0, append, suffix));
            (suffix, StderrChannel::Inherit)
        },
    };
    assert(argument_result(prefixed, command_suffix(fixture, product), 0, append, suffix));
    let list = match suffix {
        Ok(list) => list,
        Err(error) => return Err(error),
    };
    let ghost suffixed = list;
    let tail = if product.is_none() {
        let path = mock_tail(list, MockArgument::Receipt(&receipt));
        assert(mock_tail.ensures((suffixed, MockArgument::Receipt(&receipt)), path));
        match path {
            Err(error) => Err(error),
            Ok(list) => {
                let ghost with_receipt = list;
                let tail = mock_tail(list, MockArgument::ForwardFrom(2));
                assert(mock_tail.ensures((with_receipt, MockArgument::ForwardFrom(2)), tail));
                tail
            },
        }
    } else {
        Ok(list)
    };
    assert(tail_result(product, suffixed, &receipt, mock_tail, tail));
    let list = match tail {
        Ok(list) => list,
        Err(error) => return Err(error),
    };
    let ghost ready = list;
    let output = run(list, channel);
    assert(run.ensures((ready, channel), output));
    match output {
        Ok(output) => Ok((output, receipt, channel)),
        Err(error) => Err(error),
    }
}

#[derive(PartialEq,Eq)]
pub enum Platform { Mac, Linux, Unsupported }

pub fn platform(system:&str,arch:&str)->(platform:Platform)
    ensures
        (platform is Mac)==(system@=="Darwin"@ && arch@=="arm64"@),
        (platform is Linux)==(system@=="Linux"@ && arch@=="x86_64"@),
        (platform is Unsupported)==(!(platform is Mac) && !(platform is Linux)),
{
    proof {reveal_strlit("Linux");reveal_strlit("Darwin"); assert("Linux"@.len()==5);assert("Darwin"@.len()==6);}
    if equal(system,"Darwin") && equal(arch,"arm64") {Platform::Mac}
    else if equal(system,"Linux") && equal(arch,"x86_64") {Platform::Linux}
    else {Platform::Unsupported}
}

pub enum Receipt { None, Stderr, File }

/// A successful stderr observation permits a receipt-file lookup only in mock mode.
pub fn receipt<E, F>(mock: bool, stderr: Result<bool, E>, receipt_exists: F)
    -> (source: Result<Receipt, E>)
    where F: FnOnce() -> Result<bool, E>,
    requires mock && (stderr is Ok) ==> receipt_exists.requires(()),
    ensures match stderr {
        Err(error) => source == Err(error),
        Ok(has_stderr) => if mock {
            exists|present: Result<bool, E>|
                #[trigger] receipt_exists.ensures((), present)
                && match present {
                    Ok(true) => source == Ok(Receipt::File),
                    Ok(false) => source == Ok(Receipt::None),
                    Err(error) => source == Err(error),
                }
        } else {
            source == Ok(if has_stderr { Receipt::Stderr } else { Receipt::None })
        },
    },
{
    let has_stderr = match stderr {
        Ok(value) => value,
        Err(error) => return Err(error),
    };
    if !mock {
        return Ok(if has_stderr { Receipt::Stderr } else { Receipt::None });
    }
    let present = receipt_exists();
    assert(receipt_exists.ensures((), present));
    match present {
        Ok(true) => Ok(Receipt::File),
        Ok(false) => Ok(Receipt::None),
        Err(error) => Err(error),
    }
}

/// A failed decode permits ordinary stderr only for the observed decoder error types.
pub fn stderr_decode_result<T, E, F>(decoded: Result<T, E>, is_plain_error: F)
    -> (result: Result<Option<T>, E>)
    where F: FnOnce(&E) -> bool,
    requires match decoded {
        Ok(_) => true,
        Err(error) => is_plain_error.requires((&error,)),
    },
    ensures match decoded {
        Ok(value) => result == Ok(Some(value)),
        Err(error) => exists|plain: bool|
            #[trigger] is_plain_error.ensures((&error,), plain)
            && if plain { result == Ok(None) } else { result == Err(error) },
    },
{
    let error = match decoded {
        Ok(value) => return Ok(Some(value)),
        Err(error) => error,
    };
    let plain = is_plain_error(&error);
    assert(is_plain_error.ensures((&error,), plain));
    if plain { Ok(None) } else { Err(error) }
}

/// The interpreter supplies a dictionary only after decoding and checking its type.
pub fn stderr_exception<'a, T: 'a, E, F>(
    dictionary: Option<&'a T>,
    contains: F,
) -> (result: Result<Option<&'a T>, E>)
    where F: FnOnce(&'a T, &'static str) -> Result<bool, E>,
    requires dictionary is Some ==> contains.requires((dictionary->Some_0, "exception")),
    ensures
        match dictionary {
            None => result == Ok(None),
            Some(value) => exists|found: Result<bool, E>|
                #[trigger] contains.ensures((value, "exception"), found)
                && match found {
                    Ok(true) => result == Ok(Some(value)),
                    Ok(false) => result == Ok(None),
                    Err(error) => result == Err(error),
                },
        },
{
    let Some(value) = dictionary else {
        return Ok(None);
    };
    let found = contains(value, "exception");
    assert(contains.ensures((value, "exception"), found));
    match found {
        Ok(true) => Ok(Some(value)),
        Ok(false) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Run cleanup after the operation, even when it failed. A cleanup error takes precedence.
pub fn finish_with_cleanup<T, E, C, F>(outcome: Result<T, E>, cleanup: F)
    -> (result: Result<T, E>)
    where F: FnOnce() -> Result<C, E>,
    requires cleanup.requires(()),
    ensures exists|cleaned: Result<C, E>|
        #[trigger] cleanup.ensures((), cleaned)
        && match cleaned {
            Ok(_) => result == outcome,
            Err(error) => result == Err(error),
        },
{
    let cleaned = cleanup();
    assert(cleanup.ensures((), cleaned));
    match cleaned {
        Ok(_) => outcome,
        Err(error) => Err(error),
    }
}

pub enum Exception { Assertion, Os, Json, Key, Value, Other }
pub fn exception(kind:&str)->(e:Exception)
    ensures
        (e is Assertion)==(kind@=="AssertionError"@),
        (e is Os)==(kind@=="OSError"@),
        (e is Json)==(kind@=="JSONDecodeError"@),
        (e is Key)==(kind@=="KeyError"@),
        (e is Value)==(kind@=="ValueError"@),
        (e is Other)==(!(e is Assertion)&&!(e is Os)&&!(e is Json)&&!(e is Key)&&!(e is Value)),
{
    proof {
        reveal_strlit("AssertionError");reveal_strlit("OSError");reveal_strlit("JSONDecodeError");
        reveal_strlit("KeyError");reveal_strlit("ValueError");
        assert("AssertionError"@.len()==14);assert("OSError"@.len()==7);assert("JSONDecodeError"@.len()==15);
        assert("KeyError"@.len()==8);assert("ValueError"@.len()==10);
    }
    if equal(kind,"AssertionError"){Exception::Assertion}
    else if equal(kind,"OSError"){Exception::Os}
    else if equal(kind,"JSONDecodeError"){Exception::Json}
    else if equal(kind,"KeyError"){Exception::Key}
    else if equal(kind,"ValueError"){Exception::Value}
    else{Exception::Other}
}

/// Classify the decoder result after traceback attachment. A decoded document needs the fallback.
pub fn json_exception<T, E, F>(decoded: Result<T, E>, is_value_error: F)
    -> (result: Result<Option<E>, E>)
    where F: FnOnce(&E) -> bool,
    requires match decoded {
        Ok(_) => true,
        Err(error) => is_value_error.requires((&error,)),
    },
    ensures match decoded {
        Ok(_) => result == Ok(None),
        Err(error) => exists|value_error: bool|
            #[trigger] is_value_error.ensures((&error,), value_error)
            && if value_error { result == Ok(Some(error)) } else { result == Err(error) },
    },
{
    let Err(error) = decoded else {
        return Ok(None);
    };
    let value_error = is_value_error(&error);
    assert(is_value_error.ensures((&error,), value_error));
    if value_error { Ok(Some(error)) } else { Err(error) }
}

pub enum AssertionArgument<T> {
    List,
    TupleDetail(T),
    Detail(T),
}

/// A list bypasses the detail read. Otherwise a failed detail read takes precedence over truthiness.
pub fn assertion_argument<T, E, D, F>(
    tuple_is_list: bool,
    read_detail: D,
    tuple_truthy: F,
) -> (result: Result<AssertionArgument<T>, E>)
    where D: FnOnce(&'static str) -> Result<T, E>,
          F: FnOnce() -> Result<bool, E>,
    requires
        !tuple_is_list ==> read_detail.requires(("detail",)),
        forall|value: T| !tuple_is_list && #[trigger] read_detail.ensures(("detail",), Ok(value))
            ==> tuple_truthy.requires(()),
    ensures
        if tuple_is_list {
            result == Ok(AssertionArgument::List)
        } else {
            exists|detail: Result<T, E>| #[trigger] read_detail.ensures(("detail",), detail)
                && match detail {
                    Err(error) => result == Err(error),
                    Ok(value) => exists|truthy: Result<bool, E>|
                        #[trigger] tuple_truthy.ensures((), truthy)
                        && match truthy {
                            Ok(true) => result == Ok(AssertionArgument::TupleDetail(value)),
                            Ok(false) => result == Ok(AssertionArgument::Detail(value)),
                            Err(error) => result == Err(error),
                        },
                }
        },
{
    if tuple_is_list {
        return Ok(AssertionArgument::List);
    }
    let detail = read_detail("detail");
    assert(read_detail.ensures(("detail",), detail));
    let value = match detail {
        Ok(value) => value,
        Err(error) => return Err(error),
    };
    assert(read_detail.ensures(("detail",), Ok(value)));
    let truthy = tuple_truthy();
    assert(tuple_truthy.ensures((), truthy));
    match truthy {
        Ok(true) => Ok(AssertionArgument::TupleDetail(value)),
        Ok(false) => Ok(AssertionArgument::Detail(value)),
        Err(error) => Err(error),
    }
}

pub enum Raise { Plain, Chained }
pub fn raise(has_case:bool)->(raise:Raise)
    ensures (raise is Chained)==has_case, (raise is Plain)==!has_case,
{ if has_case {Raise::Chained} else {Raise::Plain} }

/// Consult the case key only after the interpreter has reconstructed the exception.
pub fn stderr_raise<E, F>(rebuilt: Result<E, E>, has_case: F)
    -> (result: Result<(E, Raise), E>)
    where F: FnOnce(&'static str) -> Result<bool, E>,
    requires rebuilt is Ok ==> has_case.requires(("case",)),
    ensures
        match rebuilt {
            Err(error) => result == Err(error),
            Ok(cause) => exists|present: Result<bool, E>|
                #[trigger] has_case.ensures(("case",), present)
                && match present {
                    Ok(true) => result == Ok((cause, Raise::Chained)),
                    Ok(false) => result == Ok((cause, Raise::Plain)),
                    Err(error) => result == Err(error),
                },
        },
{
    let cause = match rebuilt {
        Ok(cause) => cause,
        Err(error) => return Err(error),
    };
    let present = has_case("case");
    assert(has_case.ensures(("case",), present));
    match present {
        Ok(present) => Ok((cause, raise(present))),
        Err(error) => Err(error),
    }
}

pub fn traceback_frame(line: u32) -> (name: &'static str)
    ensures name == if line < 40 { "exception_from" } else { "main" },
{
    if line < 40 { "exception_from" } else { "main" }
}

pub fn traceback_features(minor: u8) -> (features: (bool, bool))
    ensures features.0 == (minor >= 11), features.1 == (minor >= 13),
{
    (minor >= 11, minor >= 13)
}

/// Apply one instruction's position. Later matching instructions replace the previous offset.
pub fn traceback_offset<E, C, F>(
    previous: i32,
    line: u32,
    instruction_line: Option<u32>,
    span: (usize, usize),
    read_columns: C,
    read_offset: F,
) -> (result: Result<i32, E>)
    where C: FnOnce() -> Result<(Option<usize>, Option<usize>), E>,
          F: FnOnce() -> Result<i32, E>,
    requires
        instruction_line == Some(line) ==> read_columns.requires(()),
        instruction_line == Some(line)
            && read_columns.ensures((), Ok((Some(span.0), Some(span.1))))
            ==> read_offset.requires(()),
    ensures
        if instruction_line != Some(line) {
            result == Ok(previous)
        } else {
            exists|columns: Result<(Option<usize>, Option<usize>), E>|
                #[trigger] read_columns.ensures((), columns)
                && match columns {
                    Err(error) => result == Err(error),
                    Ok((begin, end)) => if begin == Some(span.0) && end == Some(span.1) {
                        read_offset.ensures((), result)
                    } else {
                        result == Ok(previous)
                    },
                }
        },
{
    match instruction_line {
        Some(observed) if observed == line => {}
        _ => return Ok(previous),
    }
    let columns = read_columns();
    assert(read_columns.ensures((), columns));
    match columns {
        Err(error) => Err(error),
        Ok((Some(begin), Some(end))) if begin == span.0 && end == span.1 => {
            assert(read_columns.ensures((), Ok((Some(span.0), Some(span.1)))));
            let next = read_offset();
            assert(read_offset.ensures((), next));
            next
        }
        Ok(_) => Ok(previous),
    }
}

pub fn traceback_error<E, F>(attached: Result<(), E>, original: F) -> (error: E)
    where F: FnOnce() -> E,
    requires attached is Ok ==> original.requires(()),
    ensures match attached {
        Err(metadata) => error == metadata,
        Ok(()) => original.ensures((), error),
    },
{
    match attached {
        Err(metadata) => metadata,
        Ok(()) => original(),
    }
}

pub fn digest_matches(actual:&str,expected:&str)->(matches:bool)
    ensures matches==(actual@==expected@),
{equal(actual,expected)}

pub fn exit_code(code:i32)->(exit:i64)
    ensures exit==if code>=0{code as int}else{128-code as int},
{if code>=0{code as i64}else{128i64-code as i64}}
}
