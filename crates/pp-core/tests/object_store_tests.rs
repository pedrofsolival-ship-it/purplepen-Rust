//! Port of `PurplePen-LEVE/src/PurplePen_Tests/PurplePen/ObjectStoreTests.cs` (MSTest, 9 tests).
//!
//! The C# `TestObject` is a class whose `Equals` compares the three fields; here it is a value type with derived
//! equality. The C# `Assert.IsFalse(o == p)` compares references; the port checks that the stored object is not
//! the local one (`ptr::eq`). The expected XML texts are written with LF; the writer's CRLF is normalised.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use common::{assert_any_order, normalize_newlines};
use pp_core::object_store::{Id, ObjectStore, StorableObject};
use pp_core::undo::UndoMgr;
use pp_core::xml_input::{XmlInput, XmlInputError};
use pp_core::xml_output::{Formatting, XmlTextWriter, XmlWriterError};
use pp_dotnet::xml_convert;
use std::ptr;

/// The C# `TestObject`: an int, a string and a float, stored in the attributes `x` and `f` and in the content.
#[derive(Clone, Default, PartialEq, Debug)]
struct TestObject {
    x: i32,
    s: String,
    f: f32,
}

impl TestObject {
    /// `new TestObject(x, s, f)`.
    fn new(x: i32, s: &str, f: f32) -> TestObject {
        TestObject { x, s: s.to_string(), f }
    }
}

impl StorableObject for TestObject {
    fn element_name(&self) -> &str {
        "testobject"
    }

    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        self.x = xmlinput.get_attribute_int("x")?;
        self.f = xmlinput.get_attribute_float("f")?;
        self.s = xmlinput.get_content_string()?;
        Ok(())
    }

    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        xmloutput.write_attribute_string("x", &xml_convert::to_string_i32(self.x))?;
        xmloutput.write_attribute_string("f", &xml_convert::to_string_f32(self.f))?;
        xmloutput.write_string(&self.s)
    }
}

/// The values of a store in any order, as `objstore.All` enumerates them.
fn values(store: &ObjectStore<TestObject>) -> Vec<TestObject> {
    store.all().into_iter().map(|object| (*object).clone()).collect()
}

/// The id and value pairs of a store in any order, as `objstore.AllPairs` enumerates them.
fn pairs(store: &ObjectStore<TestObject>) -> Vec<(Id<TestObject>, TestObject)> {
    store.all_pairs().into_iter().map(|(id, object)| (id, (*object).clone())).collect()
}

/// The C# `Save` helper: an indented `XmlTextWriter` over a string, wrapped in a `testobjects` element.
fn save_store(store: &ObjectStore<TestObject>) -> String {
    let mut xmloutput = XmlTextWriter::new("utf-16");
    xmloutput.set_formatting(Formatting::Indented);
    xmloutput.write_start_document(None).unwrap();
    xmloutput.write_start_element("testobjects").unwrap();
    store.save(&mut xmloutput).unwrap();
    xmloutput.write_end_element().unwrap();
    xmloutput.write_end_document().unwrap();
    xmloutput.close().unwrap();
    normalize_newlines(&xmloutput.into_string())
}

// C#: ObjectStoreTests.AddRemove
#[test]
fn add_remove() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    undomgr.begin_command(57, "Command1").unwrap();
    let o = TestObject::new(5, "hello", 5.4);
    let id = objstore.add(&mut undomgr, &o).unwrap();
    assert_eq!(id.id, 1);
    assert!(objstore.is_present(Id::new(1)));
    let p = objstore.get(Id::new(1)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    let o = TestObject::new(6, "hi", 5.4);
    let id = objstore.add(&mut undomgr, &o).unwrap();
    assert_eq!(id.id, 2);
    assert!(objstore.is_present(Id::new(2)));
    let p = objstore.get(Id::new(2)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    objstore.remove(&mut undomgr, Id::new(1)).unwrap();
    assert!(!objstore.is_present(Id::new(1)));

    let o = TestObject::new(7, "xx", 1.1);
    let id = objstore.add(&mut undomgr, &o).unwrap();
    assert_eq!(id.id, 3);
    assert!(objstore.is_present(Id::new(3)));
    let p = objstore.get(Id::new(3)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    objstore.remove(&mut undomgr, Id::new(3)).unwrap();
    let mut count = 0;
    for x in objstore.all() {
        assert_eq!(*x, TestObject::new(6, "hi", 5.4));
        count += 1;
    }
    assert_eq!(count, 1);
    undomgr.end_command(57).unwrap();
}

// C#: ObjectStoreTests.Replace
#[test]
fn replace() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    undomgr.begin_command(57, "Command1").unwrap();
    let o = TestObject::new(5, "hello", 5.4);
    let id = objstore.add(&mut undomgr, &o).unwrap();
    assert_eq!(id.id, 1);
    assert!(objstore.is_present(Id::new(1)));
    let p = objstore.get(Id::new(1)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    let o = TestObject::new(6, "hi", 5.4);
    let id = objstore.add(&mut undomgr, &o).unwrap();
    assert_eq!(id.id, 2);
    assert!(objstore.is_present(Id::new(2)));
    let p = objstore.get(Id::new(2)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    let o = TestObject::new(11, "mr ed", 9.7);
    objstore.replace(&mut undomgr, Id::new(1), &o).unwrap();
    assert!(objstore.is_present(Id::new(1)));
    let p = objstore.get(Id::new(1)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    let o = TestObject::new(13, "baz", 2.4);
    objstore.replace(&mut undomgr, Id::new(2), &o).unwrap();
    assert!(objstore.is_present(Id::new(2)));
    let p = objstore.get(Id::new(2)).unwrap();
    assert_eq!(o, *p);
    assert!(!ptr::eq(&o, &*p));

    assert_any_order(values(&objstore), vec![TestObject::new(11, "mr ed", 9.7), TestObject::new(13, "baz", 2.4)]);
}

// C#: ObjectStoreTests.Present
#[test]
fn present() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    undomgr.begin_command(57, "Command1").unwrap();
    let id = objstore.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap();
    assert_eq!(id.id, 1);
    assert!(objstore.is_present(Id::new(1)));
    assert!(!objstore.is_present(Id::new(2)));
    objstore.check_present(Id::new(1)).unwrap();
    // C#: the call is inside try { ... Assert.Fail("should throw") } catch { }, and the catch swallows the
    // failure, so the C# test asserts nothing here. The port makes the same call and asserts nothing more.
    let _ = objstore.is_present(Id::new(2));
}

// C#: ObjectStoreTests.UndoRedo
#[test]
fn undo_redo() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    undomgr.begin_command(57, "Command1").unwrap();
    objstore.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap();
    objstore.add(&mut undomgr, &TestObject::new(7, "hi", 3.4)).unwrap();
    objstore.add(&mut undomgr, &TestObject::new(9, "bat", 9.9)).unwrap();
    undomgr.end_command(57).unwrap();

    undomgr.begin_command(58, "Command2").unwrap();
    objstore.add(&mut undomgr, &TestObject::new(11, "foo", 1.4)).unwrap();
    objstore.replace(&mut undomgr, Id::new(2), &TestObject::new(8, "goodbye", 9.4)).unwrap();
    objstore.remove(&mut undomgr, Id::new(1)).unwrap();
    undomgr.end_command(58).unwrap();

    assert_any_order(
        values(&objstore),
        vec![TestObject::new(9, "bat", 9.9), TestObject::new(11, "foo", 1.4), TestObject::new(8, "goodbye", 9.4)],
    );
    undomgr.undo(&mut objstore).unwrap();
    assert_any_order(
        values(&objstore),
        vec![TestObject::new(5, "hello", 5.4), TestObject::new(7, "hi", 3.4), TestObject::new(9, "bat", 9.9)],
    );
    undomgr.undo(&mut objstore).unwrap();
    assert_any_order(values(&objstore), vec![]);
    undomgr.redo(&mut objstore).unwrap();
    assert_any_order(
        values(&objstore),
        vec![TestObject::new(5, "hello", 5.4), TestObject::new(7, "hi", 3.4), TestObject::new(9, "bat", 9.9)],
    );
    undomgr.redo(&mut objstore).unwrap();
    assert_any_order(
        values(&objstore),
        vec![TestObject::new(9, "bat", 9.9), TestObject::new(11, "foo", 1.4), TestObject::new(8, "goodbye", 9.4)],
    );
}

// C#: ObjectStoreTests.AllPairs
#[test]
fn all_pairs() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    undomgr.begin_command(57, "Command1").unwrap();
    objstore.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap();
    objstore.add(&mut undomgr, &TestObject::new(7, "hi", 3.4)).unwrap();
    objstore.add(&mut undomgr, &TestObject::new(9, "bat", 9.9)).unwrap();
    undomgr.end_command(57).unwrap();

    undomgr.begin_command(58, "Command2").unwrap();
    objstore.add(&mut undomgr, &TestObject::new(11, "foo", 1.4)).unwrap();
    objstore.replace(&mut undomgr, Id::new(2), &TestObject::new(8, "goodbye", 9.4)).unwrap();
    objstore.remove(&mut undomgr, Id::new(1)).unwrap();
    undomgr.end_command(58).unwrap();

    assert_any_order(
        pairs(&objstore),
        vec![
            (Id::new(3), TestObject::new(9, "bat", 9.9)),
            (Id::new(4), TestObject::new(11, "foo", 1.4)),
            (Id::new(2), TestObject::new(8, "goodbye", 9.4)),
        ],
    );
}

// C#: ObjectStoreTests.Save
#[test]
fn save() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    undomgr.begin_command(57, "Command1").unwrap();
    objstore.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap();
    objstore.add(&mut undomgr, &TestObject::new(7, "hi", 3.4)).unwrap();
    objstore.add(&mut undomgr, &TestObject::new(9, "bat", 9.9)).unwrap();
    undomgr.end_command(57).unwrap();

    undomgr.begin_command(58, "Command2").unwrap();
    objstore.add(&mut undomgr, &TestObject::new(11, "foo", 1.4)).unwrap();
    objstore.replace(&mut undomgr, Id::new(2), &TestObject::new(8, "goodbye", 9.4)).unwrap();
    objstore.remove(&mut undomgr, Id::new(1)).unwrap();
    undomgr.end_command(58).unwrap();

    assert_eq!(
        save_store(&objstore),
        r#"<?xml version="1.0" encoding="utf-16"?>
<testobjects>
  <testobject id="2" x="8" f="9.4">goodbye</testobject>
  <testobject id="3" x="9" f="9.9">bat</testobject>
  <testobject id="4" x="11" f="1.4">foo</testobject>
</testobjects>"#
    );
}

// C#: ObjectStoreTests.Load
#[test]
fn load() {
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    let xml_text = r#"<?xml version="1.0" encoding="utf-16"?>
<testobjects>
  <testobject id="2" x="8" f="9.4">goodbye</testobject>
  <testobject id="3" x="9" f="9.9">bat</testobject>
  <testobject id="4" x="11" f="1.4">foo</testobject>
</testobjects>"#;
    let mut xmlinput = XmlInput::from_text(xml_text, "testfile").unwrap();
    xmlinput.check_element("testobjects").unwrap();
    xmlinput.read().unwrap();
    objstore.load(&mut xmlinput).unwrap();
    xmlinput.dispose();

    assert_any_order(
        pairs(&objstore),
        vec![
            (Id::new(3), TestObject::new(9, "bat", 9.9)),
            (Id::new(4), TestObject::new(11, "foo", 1.4)),
            (Id::new(2), TestObject::new(8, "goodbye", 9.4)),
        ],
    );
}

// C#: ObjectStoreTests.LoadModifySave
#[test]
fn load_modify_save() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    let xml_text = r#"<?xml version="1.0" encoding="utf-16"?>
<testobjects>
  <testobject id="2" x="8" f="9.4">goodbye</testobject>
  <testobject id="4" x="11" f="1.4">foo</testobject>
</testobjects>"#;
    let mut xmlinput = XmlInput::from_text(xml_text, "testfile").unwrap();
    xmlinput.check_element("testobjects").unwrap();
    xmlinput.read().unwrap();
    objstore.load(&mut xmlinput).unwrap();
    xmlinput.dispose();

    undomgr.begin_command(57, "Command1").unwrap();
    let id = objstore.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap();
    assert_eq!(id.id, 5);
    let id = objstore.add(&mut undomgr, &TestObject::new(9, "bat", 9.9)).unwrap();
    assert_eq!(id.id, 6);
    undomgr.end_command(57).unwrap();

    undomgr.begin_command(58, "Command2").unwrap();
    objstore.replace(&mut undomgr, Id::new(2), &TestObject::new(-9, "elvis", 9.1)).unwrap();
    objstore.remove(&mut undomgr, Id::new(4)).unwrap();
    undomgr.end_command(58).unwrap();

    assert_eq!(
        save_store(&objstore),
        r#"<?xml version="1.0" encoding="utf-16"?>
<testobjects>
  <testobject id="2" x="-9" f="9.1">elvis</testobject>
  <testobject id="5" x="5" f="5.4">hello</testobject>
  <testobject id="6" x="9" f="9.9">bat</testobject>
</testobjects>"#
    );
}

// C#: ObjectStoreTests.ChangeNum
#[test]
fn change_num() {
    let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
    let mut objstore: ObjectStore<TestObject> = ObjectStore::new();
    let mut change_num = objstore.change_num();
    undomgr.begin_command(57, "Command1").unwrap();
    let o = TestObject::new(5, "hello", 5.4);
    let _id = objstore.add(&mut undomgr, &o).unwrap();
    assert!(change_num < objstore.change_num());
    change_num = objstore.change_num();
    objstore.remove(&mut undomgr, Id::new(1)).unwrap();
    assert!(change_num < objstore.change_num());
    change_num = objstore.change_num();
    let _id = objstore.add(&mut undomgr, &o).unwrap();
    assert!(change_num < objstore.change_num());
    change_num = objstore.change_num();
    objstore.replace(&mut undomgr, Id::new(2), &o).unwrap();
    assert!(change_num < objstore.change_num());
    change_num = objstore.change_num();
    undomgr.end_command(57).unwrap();
    undomgr.undo(&mut objstore).unwrap();
    assert!(change_num < objstore.change_num());
    change_num = objstore.change_num();
    undomgr.redo(&mut objstore).unwrap();
    assert!(change_num < objstore.change_num());
    // C#: the last `changeNum = objstore.ChangeNum;` is not checked; it is read here so that it is not dropped.
    change_num = objstore.change_num();
    let _ = change_num;
}
