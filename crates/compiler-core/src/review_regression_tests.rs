use crate::test_support;

#[test]
fn qualified_fields_preserve_constant_roots_and_local_shadowing() {
    for declaration in [
        "const C=S{Value:1}\nfunc main(){C.Value=2}",
        "func main(){const C=S{Value:1};C.Value=2}",
    ] {
        assert!(
            test_support::compile(
                &format!("package main\ntype S struct{{Value:u32}}\n{declaration}\n"),
                None
            )
            .is_err()
        );
    }
    assert!(
        test_support::compile(
            "package main\nimport \"test/shared\"\nfunc main(){shared.C.Value=2}\n",
            Some("package shared\ntype S struct{Value:u32}\nconst C=S{Value:1}\n")
        )
        .is_err()
    );
    test_support::compile("package main\ntype S struct{Value:u32}\nconst C=S{Value:1}\nfunc main(){var C:S;C.Value=2}\n",None).expect("a mutable local shadows the package constant");
}

#[test]
fn scalar_compound_assignment_applies_custom_priority_and_result_type() {
    for target in ["n", "record.Value", "*pointer"] {
        for operation in [format!("{target}+=1"), format!("{target}++")] {
            let source = format!(
                "package main\ntype N i32\ntype Record struct{{Value:N}}\noperator(n:N)+(x:N)->bool{{return true}}\nfunc main(){{var n:N;var record:Record;pointer:=&n;{operation}}}\n"
            );
            let error = test_support::compile(&source, None)
                .expect_err("selected custom result must match storage");
            assert!(!format!("{error:?}").contains("internal MIR"));
        }
    }
}

#[test]
fn unused_function_bodies_obey_declaration_scope_rules() {
    let declarations = [
        "func unused(x:u32){var x:u32}",
        "func unused(x:u32){const y=1;var y:u32}",
        "func unused(x:u32){var y:u32;const y=1}",
        "func unused(x:u32){x:=x}",
        "func unused(x:u32){_:=x}",
        "func unused(x:u32){y,y:=x,x}",
        "func unused(x:u32){const y=1;y,z:=1,x;_=z}",
        "func unused(x:u32,x:u32){}",
        "type Box struct{Value:u32}\nfunc(b:Box) unused(){var b:Box}",
    ];
    for declaration in declarations {
        assert!(
            test_support::compile(
                &format!("package main\n{declaration}\nfunc main(){{}}\n"),
                None
            )
            .is_err(),
            "{declaration}"
        );
    }
    test_support::compile("package main\nfunc unused(x:u32){x,y:=x,x;_=y;{var x:u32;_=x};{x:=x;_=x};const z=1;_=z;{z,w:=x,x;_=z;_=w}}\nfunc main(){_ = unused }\n",None).expect("nested shadowing and same-block variable reuse remain valid");
}

#[test]
fn nested_index_assignment_preserves_readonly_rules() {
    for target in ["A[idx[i]]", "A[(idx[i])]"] {
        let source = format!(
            "package main\nconst A=[1]u32{{1}}\nfunc main(){{idx:=[1]u32{{0}};var i:u32;{target}=5}}\n"
        );
        let error = test_support::compile(&source, None).expect_err("constant array is readonly");
        assert!(!format!("{error:?}").contains("internal MIR"));
    }
}

#[test]
fn builtin_unary_results_match_requested_type() {
    for op in ["-", "+", "^"] {
        for body in [
            format!("func main(){{var x:u8;var y:i32={op}x;_=y}}"),
            format!("func f(x:u8)->i32{{return {op}x}}\nfunc main(){{}}"),
            format!("func f(x:i32){{}}\nfunc main(){{var x:u8;f({op}x)}}"),
        ] {
            let error = test_support::compile(&format!("package main\n{body}\n"), None)
                .expect_err("unary result retains operand type");
            assert!(!format!("{error:?}").contains("internal MIR"), "{error:?}");
        }
    }
}

#[test]
fn here_is_runtime_and_old_source_location_names_are_available() {
    for expression in ["here()", "here()+\"!\"", "[1]string{here()}"] {
        let source = format!("package main\nconst X={expression}\nfunc main(){{}}\n");
        assert!(
            test_support::compile(&source, None).is_err(),
            "{expression}"
        );
    }
    let source = "package main\nfunc thisFile()->string{return here()}\nfunc main(){var thisLine=1;_=thisLine;_=thisFile()}\n";
    test_support::compile(source, None).expect("old builtin names can be used in declarations");
}

#[test]
fn operator_context_respects_receiver_addressability() {
    test_support::compile("package main\ntype N i32\noperator(n:*N)+(_:u8)->N{return 9 as N}\nfunc get()->N{return 1 as N}\nfunc main(){var n:N=get()+1;_=n;var m:N;m+=1}\n",None).expect("nonaddressable receiver uses builtin context");
}

#[test]
fn qualified_index_respects_value_shadowing() {
    test_support::compile("package main\nimport p \"test/shared\"\ntype S struct{Id:[1]func()->u32}\nfunc one()->u32{return 1}\nfunc main(){var g:func(u32)->u32=p.Id;_=g; p:=S{Id:[1]func()->u32{one}};var i:u32;var f:func()->u32=p.Id[i];_=f()}\n",Some("package shared\nfunc Id(x:u32)->u32{return x}\n")).expect("local value precedes imported function lookup");
}

#[test]
fn fixed_boolean_results_fit_indexed_assignment() {
    for value in [
        "1<2",
        "1==2",
        "!(1==2)",
        "true&&false",
        "false||true",
        "true",
    ] {
        let source = format!("package main\ntype B [1]bool\nfunc main(){{var b:B;b[0]={value}}}\n");
        test_support::compile(&source, None).expect("indexed assignment accepts bool expressions");
    }
}

#[test]
fn indexed_float_updates_use_the_selected_numeric_one() {
    for body in [
        "var a:[1]f32;a[0]++;a[0]--",
        "var a:[1]F;a[0]++;a[0]--",
        "var a:[1]f32;var p:*[1]f32=&a;p[0]++;p[0]--",
    ] {
        test_support::compile(
            &format!("package main\ntype F f32\nfunc main(){{{body}}}\n"),
            None,
        )
        .expect("builtin float update");
    }
    test_support::compile("package main\ntype F f32\noperator(n:F)+(_:u8)->F{return n}\noperator(n:F)-(_:u8)->F{return n}\ntype B [1]F\nfunc main(){var b:B;b[0]++;b[0]--}\n",None).expect("custom numeric RHS determines one type");
}
