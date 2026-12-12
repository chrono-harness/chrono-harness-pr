use std::env;
use std::fs;
use std::path::{Path,PathBuf};
use std::process::{Command,Output,exit};
#[derive(Debug,PartialEq)]
struct Observed{code:Option<i32>,stdout:Vec<u8>,stderr:Vec<u8>,calls:Option<Vec<u8>>,delivered:Option<Vec<u8>>,leftover:Vec<String>}
fn invoke(python:&Path,archive:&Path,suite:&Path,work:&Path,args:&[&str],tape:Option<&str>)->Observed{
    fs::copy(archive,suite.join("contract.py")).unwrap();
    for file in ["calls.jsonl","delivered.jsonl","tape.json"]{if work.join(file).exists(){fs::remove_file(work.join(file)).unwrap();}}
    if let Some(data)=tape{fs::write(work.join("tape.json"),data).unwrap();}
    let actual=if args==["--mock-gh","relative"]{work.join("relative.py")}else{suite.join("contract.py")};
    if actual!=suite.join("contract.py"){fs::copy(archive,&actual).unwrap();}
    let argument=if args==["--mock-gh","relative"]{Path::new("relative.py")}else{&actual};
    let Output{status,stdout,stderr}=Command::new(python).args(["-I","-B"]).arg(argument).args(args).env("TMPDIR",work.join("tmp")).current_dir(work).output().unwrap();
    let mut leftover=fs::read_dir(work.join("tmp")).unwrap().map(|e|e.unwrap().file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();leftover.sort();
    Observed{code:status.code(),stdout,stderr,calls:fs::read(work.join("calls.jsonl")).ok(),delivered:fs::read(work.join("delivered.jsonl")).ok(),leftover}
}
fn main(){
    let a:Vec<_>=env::args_os().skip(1).map(PathBuf::from).collect();let root=&a[5];fs::create_dir(root).unwrap();
    let work=root.join("unrelated cwd");let suite=root.join("distributed pair");fs::create_dir(&work).unwrap();fs::create_dir(work.join("tmp")).unwrap();fs::create_dir(&suite).unwrap();fs::copy(&a[3],suite.join("historical.json")).unwrap();
    let product=a[4].to_str().unwrap();
    let mut failure=false;
    for (tag,args,tape) in [
        ("historical-50-and-adversarial-25",vec![product],None),("help",vec!["--help"],None),("missing-arg",vec![],None),("missing-product",vec!["./not present"],None),
        ("extra-arg",vec!["one","two"],None),("unknown-arg",vec!["--other"],None),("missing-tape",vec!["--mock-gh","bad"],None),("empty-tape",vec!["--mock-gh","bad"],Some("[]")),
        ("relative-entry",vec!["--mock-gh","relative"],Some("[]")),("invalid-tape",vec!["--mock-gh","bad"],Some("<invalid>")),("invalid-request",vec!["--mock-gh","api","/repos/a/b/limit"],Some("[{}]")),
    ] {
        let old=invoke(&a[0],&a[1],&suite,&work,&args,tape);let new=invoke(&a[0],&a[2],&suite,&work,&args,tape);
        let ok=old==new&&(tag!="historical-50-and-adversarial-25"||new.code==Some(0)&&new.stdout.len()==4616&&new.stderr.is_empty());
        println!("{tag} {} exit={:?} stdout={} stderr={}",if ok{"pass"}else{"FAIL"},new.code,new.stdout.len(),new.stderr.len());
        if !ok{failure=true;eprintln!("{tag}: original\n{}\ncandidate\n{}",String::from_utf8_lossy(&old.stderr),String::from_utf8_lossy(&new.stderr));}
    }
    if failure{exit(1)}
}
