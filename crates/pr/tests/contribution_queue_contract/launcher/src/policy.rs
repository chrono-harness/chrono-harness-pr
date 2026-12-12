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
pub fn receipt(mock:bool, stderr:bool, exists:bool)->(source:Receipt)
    ensures (source is File)==(mock && exists), (source is Stderr)==(!mock && stderr),
        (source is None)==(!(source is File) && !(source is Stderr)),
{ if mock && exists {Receipt::File} else if !mock && stderr {Receipt::Stderr} else {Receipt::None} }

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

pub enum Raise { Plain, Chained }
pub fn raise(has_case:bool)->(raise:Raise)
    ensures (raise is Chained)==has_case, (raise is Plain)==!has_case,
{ if has_case {Raise::Chained} else {Raise::Plain} }

pub fn digest_matches(actual:&str,expected:&str)->(matches:bool)
    ensures matches==(actual@==expected@),
{equal(actual,expected)}

pub fn exit_code(code:i32)->(exit:i64)
    ensures exit==if code>=0{code as int}else{128-code as int},
{if code>=0{code as i64}else{128i64-code as i64}}
}
