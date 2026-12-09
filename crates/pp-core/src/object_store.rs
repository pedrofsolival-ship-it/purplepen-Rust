//! The typed identifier [`Id`], the trait [`StorableObject`] and the [`ObjectStore`] of `PurplePenCore/ObjectStore.cs`:
//! a simple hash table indexed by `Id<T>` with undo and redo through the [`UndoMgr`](crate::undo::UndoMgr) and
//! simple XML persistence. Use one store for each type of object.
//!
//! Objects are immutable once stored: the store keeps an `Arc<T>`, `add` and `replace` store a clone of the
//! object passed in, and [`ObjectStore::get`] returns the shared `Arc<T>`. To change an object, clone it, change
//! the clone and `replace` it, which is what the C# code does. The store enumerates in the order of a .NET
//! `Dictionary` (see [`pp_dotnet::dictionary`]), so `save` writes the objects in the same order as the C# program,
//! also after removals, additions, undo and redo.

use crate::errors::ApplicationException;
use crate::undo::{UndoMgr, UndoableAction};
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::dictionary::Dictionary;
use pp_dotnet::xml_convert;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::Arc;

/// A semi-opaque handle for ids, so that ids of different types are different types (`Id<T>`). The number 0
/// is [`Id::none`].
pub struct Id<T> {
    /// The number of the id (`id`).
    pub id: i32,
    /// Marks the type of object the id refers to.
    marker: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// Creates an id from its number (`new Id<T>(id)`).
    pub const fn new(id: i32) -> Id<T> {
        Id { id, marker: PhantomData }
    }

    /// The id that refers to nothing (`Id<T>.None`).
    pub const fn none() -> Id<T> {
        Id::new(0)
    }

    /// True for the id that refers to nothing (`IsNone`).
    pub fn is_none(&self) -> bool {
        self.id == 0
    }

    /// True for an id that refers to something (`IsNotNone`).
    pub fn is_not_none(&self) -> bool {
        self.id != 0
    }
}

impl<T> Clone for Id<T> {
    /// Ids are plain numbers.
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Id<T> {}

impl<T> PartialEq for Id<T> {
    /// Ids are equal when their numbers are equal.
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Id<T> {}

impl<T> Hash for Id<T> {
    /// Hashes the number.
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl<T> Default for Id<T> {
    /// The id that refers to nothing.
    fn default() -> Self {
        Id::none()
    }
}

impl<T> fmt::Debug for Id<T> {
    /// Writes `Id(number)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({})", self.id)
    }
}

impl<T> fmt::Display for Id<T> {
    /// Writes the number (`ToString`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.id)
    }
}

/// What an object must provide to be kept in an [`ObjectStore`]: cloning, a default value to read into, XML
/// reading and writing, and being usable from several threads (stored objects are shared as `Arc<T>`).
pub trait StorableObject: Clone + Default + Send + Sync + 'static {
    /// The element name used by `load` and `save`; the same for all objects of the type (`ElementName`).
    fn element_name(&self) -> &str;

    /// The input is on an element named [`StorableObject::element_name`]. Reads the attributes and content and
    /// leaves the input on the next element (`ReadAttributesAndContent`).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError>;

    /// The start element has been written. Writes the attributes and content, but not the end element
    /// (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError>;
}

/// The errors of the store.
#[derive(Debug, Clone, PartialEq)]
pub enum ObjectStoreError {
    /// A rule of the undo manager or of the store was broken (`ApplicationException`): recording outside a
    /// command, an object that is not present.
    Application(ApplicationException),
    /// The id is not in the store (`KeyNotFoundException`).
    KeyNotFound(String),
    /// Reading the XML failed.
    Xml(XmlInputError),
    /// Writing the XML failed.
    Writer(XmlWriterError),
}

impl fmt::Display for ObjectStoreError {
    /// Writes the message of the underlying error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ObjectStoreError::Application(e) => write!(f, "{e}"),
            ObjectStoreError::KeyNotFound(message) => write!(f, "{message}"),
            ObjectStoreError::Xml(e) => write!(f, "{e}"),
            ObjectStoreError::Writer(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ObjectStoreError {}

impl From<ApplicationException> for ObjectStoreError {
    /// An error of the undo manager.
    fn from(e: ApplicationException) -> Self {
        ObjectStoreError::Application(e)
    }
}

impl From<XmlInputError> for ObjectStoreError {
    /// An error of the XML input.
    fn from(e: XmlInputError) -> Self {
        ObjectStoreError::Xml(e)
    }
}

impl From<XmlWriterError> for ObjectStoreError {
    /// An error of the XML output.
    fn from(e: XmlWriterError) -> Self {
        ObjectStoreError::Writer(e)
    }
}

/// Something that holds the store of the objects of type `T`: the target that the undo actions of that store
/// are applied to. A store is its own host; the stores of an event database are hosted together, so that one
/// undo manager serves them all.
pub trait StoreHost<T: StorableObject> {
    /// The store of the objects of type `T`.
    fn store_mut(&mut self) -> &mut ObjectStore<T>;
}

impl<T: StorableObject> StoreHost<T> for ObjectStore<T> {
    /// A store hosts itself.
    fn store_mut(&mut self) -> &mut ObjectStore<T> {
        self
    }
}

/// The action entered in the undo manager for any change of the store. `before` and `after` are both set for
/// a replace, only `after` for an insert and only `before` for a remove. It is plain data: the store it
/// changes is found through the [`StoreHost`] it is applied to.
struct ObjectStoreChange<T> {
    /// The id of the changed object.
    id: Id<T>,
    /// The object before the change, `None` for an insert.
    before: Option<Arc<T>>,
    /// The object after the change, `None` for a remove.
    after: Option<Arc<T>>,
}

impl<T: StorableObject, H: StoreHost<T> + ?Sized> UndoableAction<H> for ObjectStoreChange<T> {
    /// Puts back the object as it was before the change.
    fn undo(&mut self, target: &mut H) {
        target.store_mut().modify(self.id, self.before.as_ref());
    }

    /// Makes the change again.
    fn redo(&mut self, target: &mut H) {
        target.store_mut().modify(self.id, self.after.as_ref());
    }
}

/// A store of one type of object, indexed by [`Id`]. It owns its objects; the undo manager that gets a record
/// of every change is passed to the changing functions.
pub struct ObjectStore<T: StorableObject> {
    /// The objects, enumerated in .NET `Dictionary` order.
    dict: Dictionary<Id<T>, Arc<T>>,
    /// The next number to give to an added object.
    next: i32,
    /// Incremented on every change.
    changenum: i32,
}

impl<T: StorableObject> Default for ObjectStore<T> {
    /// An empty store.
    fn default() -> Self {
        ObjectStore::new()
    }
}

impl<T: StorableObject> ObjectStore<T> {
    /// Creates an empty store (`new ObjectStore<T>(undomgr)`; the undo manager is passed to each change).
    pub fn new() -> ObjectStore<T> {
        ObjectStore { dict: Dictionary::new(), next: 1, changenum: 0 }
    }

    /// The change number, which increases after each change (`ChangeNum`).
    pub fn change_num(&self) -> i32 {
        self.changenum
    }

    /// Sets the object of the id to `to`, or removes it when `to` is `None`: the undo and redo of a change.
    fn modify(&mut self, id: Id<T>, to: Option<&Arc<T>>) {
        match to {
            None => {
                self.dict.remove(&id);
            }
            Some(object) => {
                self.dict.insert(id, Arc::clone(object));
            }
        }
        self.changenum += 1;
    }

    /// Records a change in the undo manager.
    fn record<H: StoreHost<T> + ?Sized>(
        undomgr: &mut UndoMgr<H>,
        id: Id<T>,
        before: Option<Arc<T>>,
        after: Option<Arc<T>>,
    ) -> Result<(), ObjectStoreError> {
        undomgr.record_action(Box::new(ObjectStoreChange { id, before, after }))?;
        Ok(())
    }

    /// The error for an id that is not in the store.
    fn key_not_found(id: Id<T>) -> ObjectStoreError {
        ObjectStoreError::KeyNotFound(format!("The given key '{id}' was not present in the dictionary."))
    }

    /// Adds an object and returns its id. A clone is stored (`Add`). The change is made before it is recorded,
    /// so it stays when the recording fails, as in the C# code.
    pub fn add<H: StoreHost<T> + ?Sized>(
        &mut self,
        undomgr: &mut UndoMgr<H>,
        obj: &T,
    ) -> Result<Id<T>, ObjectStoreError> {
        let new_object = Arc::new(obj.clone());
        let id = Id::new(self.next);
        self.dict.insert(id, Arc::clone(&new_object));
        self.next = self.next.wrapping_add(1);
        self.changenum += 1;
        Self::record(undomgr, id, None, Some(new_object))?;
        Ok(id)
    }

    /// Removes the object with the given id (`Remove`).
    pub fn remove<H: StoreHost<T> + ?Sized>(
        &mut self,
        undomgr: &mut UndoMgr<H>,
        id: Id<T>,
    ) -> Result<(), ObjectStoreError> {
        let old_object = self.dict.get(&id).cloned().ok_or_else(|| Self::key_not_found(id))?;
        self.dict.remove(&id);
        self.changenum += 1;
        Self::record(undomgr, id, Some(old_object), None)
    }

    /// Replaces the object with the given id by a clone of a new object (`Replace`).
    pub fn replace<H: StoreHost<T> + ?Sized>(
        &mut self,
        undomgr: &mut UndoMgr<H>,
        id: Id<T>,
        obj: &T,
    ) -> Result<(), ObjectStoreError> {
        let new_object = Arc::new(obj.clone());
        let old_object = self.dict.get(&id).cloned().ok_or_else(|| Self::key_not_found(id))?;
        self.dict.insert(id, Arc::clone(&new_object));
        self.changenum += 1;
        Self::record(undomgr, id, Some(old_object), Some(new_object))
    }

    /// The object with the given id (`this[id]`). It is not cloned: the shared object must not be changed (it
    /// cannot be, without cloning it first).
    pub fn get(&self, id: Id<T>) -> Result<Arc<T>, ObjectStoreError> {
        self.dict.get(&id).cloned().ok_or_else(|| Self::key_not_found(id))
    }

    /// True when the id is present (`IsPresent`).
    pub fn is_present(&self, id: Id<T>) -> bool {
        self.dict.contains_key(&id)
    }

    /// An error when the id is not present (`CheckPresent`).
    pub fn check_present(&self, id: Id<T>) -> Result<(), ObjectStoreError> {
        if self.is_present(id) {
            Ok(())
        } else {
            let full = std::any::type_name::<T>();
            let type_name = full.rsplit("::").next().unwrap_or(full);
            Err(ApplicationException::new(format!("Object of type {type_name} with id {id} is not present")).into())
        }
    }

    /// All the objects, in the enumeration order of a .NET `Dictionary` (`All`).
    pub fn all(&self) -> Vec<Arc<T>> {
        self.dict.values().cloned().collect()
    }

    /// All the ids, in the enumeration order of a .NET `Dictionary` (`AllIds`).
    pub fn all_ids(&self) -> Vec<Id<T>> {
        self.dict.keys().copied().collect()
    }

    /// All the objects with their ids, in the enumeration order of a .NET `Dictionary` (`AllPairs`).
    pub fn all_pairs(&self) -> Vec<(Id<T>, Arc<T>)> {
        self.dict.iter().map(|(id, object)| (*id, Arc::clone(object))).collect()
    }

    /// The number of objects in the store.
    pub fn count(&self) -> usize {
        self.dict.len()
    }

    /// Changes a stored object directly, bypassing the undo manager and the change number, as the load-time
    /// fixes of `EventDB.Load` do in C# by modifying the stored objects. Not for normal changes: those clone
    /// the object and call [`ObjectStore::replace`].
    pub(crate) fn update_in_place<R>(
        &mut self,
        id: Id<T>,
        change: impl FnOnce(&mut T) -> R,
    ) -> Result<R, ObjectStoreError> {
        let mut object = self.dict.get(&id).cloned().ok_or_else(|| Self::key_not_found(id))?;
        let result = change(Arc::make_mut(&mut object));
        self.dict.insert(id, object);
        Ok(result)
    }

    /// Loads objects from an `XmlInput`: reads as many of the right elements as it can find in a row and stops
    /// at the first element with another name (`Load`). The loaded objects are not recorded for undo.
    pub fn load(&mut self, xmlinput: &mut XmlInput) -> Result<(), ObjectStoreError> {
        let element = T::default().element_name().to_string();
        xmlinput.move_to_content()?;
        while xmlinput.name() == element {
            let id = Id::<T>::new(xmlinput.get_attribute_int("id")?);
            let mut obj = T::default();
            obj.read_attributes_and_content(xmlinput)?;
            if self.is_present(id) {
                return Err(xmlinput.bad_xml(&format!("Duplicate id '{id}'")).into());
            }
            self.dict.insert(id, Arc::new(obj));
            if id.id.wrapping_add(1) > self.next {
                self.next = id.id.wrapping_add(1);
            }
            xmlinput.move_to_content()?;
        }
        self.changenum += 1;
        Ok(())
    }

    /// Saves all the objects to an XML writer, one element for each, in enumeration order (`Save`).
    pub fn save(&self, xmloutput: &mut XmlTextWriter) -> Result<(), ObjectStoreError> {
        for (id, object) in self.dict.iter() {
            xmloutput.write_start_element(object.element_name())?;
            xmloutput.write_attribute_string("id", &xml_convert::to_string_i32(id.id))?;
            object.write_attributes_and_content(xmloutput)?;
            xmloutput.write_end_element()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_output::Formatting;

    /// The test object of `ObjectStoreTests`.
    #[derive(Clone, Default, PartialEq, Debug)]
    struct TestObject {
        x: i32,
        s: String,
        f: f32,
    }

    impl TestObject {
        /// Creates a test object.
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

    /// The commands of the `Save` test: three adds, then an add, a replace and a remove.
    fn build() -> (UndoMgr<ObjectStore<TestObject>>, ObjectStore<TestObject>) {
        let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
        let mut store: ObjectStore<TestObject> = ObjectStore::new();
        undomgr.begin_command(57, "Command1").unwrap();
        store.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap();
        store.add(&mut undomgr, &TestObject::new(7, "hi", 3.4)).unwrap();
        store.add(&mut undomgr, &TestObject::new(9, "bat", 9.9)).unwrap();
        undomgr.end_command(57).unwrap();
        undomgr.begin_command(58, "Command2").unwrap();
        store.add(&mut undomgr, &TestObject::new(11, "foo", 1.4)).unwrap();
        store.replace(&mut undomgr, Id::new(2), &TestObject::new(8, "goodbye", 9.4)).unwrap();
        store.remove(&mut undomgr, Id::new(1)).unwrap();
        undomgr.end_command(58).unwrap();
        (undomgr, store)
    }

    /// Saves a store the way the tests do.
    fn save(store: &ObjectStore<TestObject>) -> String {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).unwrap();
        w.write_start_element("testobjects").unwrap();
        store.save(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        w.into_string().replace("\r\n", "\n")
    }

    /// `AddRemove`: ids are never reused, stored objects are clones, removals take effect.
    #[test]
    fn add_remove() {
        let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
        let mut store: ObjectStore<TestObject> = ObjectStore::new();
        undomgr.begin_command(57, "Command1").unwrap();
        let o = TestObject::new(5, "hello", 5.4);
        let id = store.add(&mut undomgr, &o).unwrap();
        assert_eq!(id.id, 1);
        assert!(store.is_present(Id::new(1)));
        let p = store.get(Id::new(1)).unwrap();
        assert_eq!(*p, o);
        assert!(!std::ptr::eq(&o, &*p));
        store.add(&mut undomgr, &TestObject::new(6, "hi", 5.4)).unwrap();
        store.remove(&mut undomgr, Id::new(1)).unwrap();
        assert!(!store.is_present(Id::new(1)));
        let id = store.add(&mut undomgr, &TestObject::new(7, "xx", 1.1)).unwrap();
        assert_eq!(id.id, 3);
        store.remove(&mut undomgr, Id::new(3)).unwrap();
        assert_eq!(store.all().len(), 1);
        assert_eq!(*store.all()[0], TestObject::new(6, "hi", 5.4));
        assert!(matches!(store.remove(&mut undomgr, Id::new(9)), Err(ObjectStoreError::KeyNotFound(_))));
        assert!(matches!(store.get(Id::new(9)), Err(ObjectStoreError::KeyNotFound(_))));
        undomgr.end_command(57).unwrap();
    }

    /// `Present`: `check_present` fails for an id that is not there; a change outside a command is an error.
    #[test]
    fn present_and_outside_command() {
        let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
        let mut store: ObjectStore<TestObject> = ObjectStore::new();
        assert!(matches!(store.add(&mut undomgr, &TestObject::default()), Err(ObjectStoreError::Application(_))));
        undomgr.rollback(&mut store).unwrap_err();
        undomgr.begin_command(1, "c").unwrap();
        // The object was added before the failure was seen, as in the C# code.
        assert_eq!(store.get(Id::new(1)).unwrap().x, 0);
        store.check_present(Id::new(1)).unwrap();
        let error = store.check_present(Id::new(2)).unwrap_err();
        assert_eq!(error.to_string(), "Object of type TestObject with id 2 is not present");
    }

    /// `UndoRedo` and `AllPairs`.
    #[test]
    fn undo_redo_and_pairs() {
        let (mut undomgr, mut store) = build();
        let values = |s: &ObjectStore<TestObject>| s.all().iter().map(|o| o.x).collect::<Vec<_>>();
        assert_eq!(values(&store), vec![8, 9, 11]);
        let pairs = store.all_pairs();
        assert_eq!(pairs.iter().map(|(id, _)| id.id).collect::<Vec<_>>(), vec![2, 3, 4]);
        assert_eq!(*pairs[2].1, TestObject::new(11, "foo", 1.4));
        undomgr.undo(&mut store).unwrap();
        let mut v = values(&store);
        v.sort_unstable();
        assert_eq!(v, vec![5, 7, 9]);
        undomgr.undo(&mut store).unwrap();
        assert!(values(&store).is_empty());
        undomgr.redo(&mut store).unwrap();
        let mut v = values(&store);
        v.sort_unstable();
        assert_eq!(v, vec![5, 7, 9]);
        undomgr.redo(&mut store).unwrap();
        let mut v = values(&store);
        v.sort_unstable();
        assert_eq!(v, vec![8, 9, 11]);
    }

    /// `Save`: the objects are written in .NET dictionary order (the slot of the removed object 1 is reused
    /// by the object added after it).
    #[test]
    fn save_in_dictionary_order() {
        let (_undomgr, store) = build();
        // Command2 adds id 4 first, replaces 2, then removes 1: slot 0 is free but nothing is added after.
        assert_eq!(
            save(&store),
            "<?xml version=\"1.0\" encoding=\"utf-16\"?>\n<testobjects>\n  <testobject id=\"2\" x=\"8\" f=\"9.4\">goodbye</testobject>\n  <testobject id=\"3\" x=\"9\" f=\"9.9\">bat</testobject>\n  <testobject id=\"4\" x=\"11\" f=\"1.4\">foo</testobject>\n</testobjects>"
        );
    }

    /// `Load` and `LoadModifySave`: ids continue after the highest loaded id; removal then addition reuses the slot.
    #[test]
    fn load_modify_save() {
        let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
        let mut store: ObjectStore<TestObject> = ObjectStore::new();
        let xml = "<?xml version=\"1.0\" encoding=\"utf-16\"?>\n<testobjects>\n  <testobject id=\"2\" x=\"8\" f=\"9.4\">goodbye</testobject>\n  <testobject id=\"4\" x=\"11\" f=\"1.4\">foo</testobject>\n</testobjects>";
        let mut input = XmlInput::from_text(xml, "testfile").unwrap();
        input.check_element("testobjects").unwrap();
        input.read().unwrap();
        let before = store.change_num();
        store.load(&mut input).unwrap();
        input.dispose();
        assert!(store.change_num() > before);
        assert_eq!(store.count(), 2);

        undomgr.begin_command(57, "Command1").unwrap();
        assert_eq!(store.add(&mut undomgr, &TestObject::new(5, "hello", 5.4)).unwrap().id, 5);
        assert_eq!(store.add(&mut undomgr, &TestObject::new(9, "bat", 9.9)).unwrap().id, 6);
        undomgr.end_command(57).unwrap();
        undomgr.begin_command(58, "Command2").unwrap();
        store.replace(&mut undomgr, Id::new(2), &TestObject::new(-9, "elvis", 9.1)).unwrap();
        store.remove(&mut undomgr, Id::new(4)).unwrap();
        undomgr.end_command(58).unwrap();
        assert_eq!(
            save(&store),
            "<?xml version=\"1.0\" encoding=\"utf-16\"?>\n<testobjects>\n  <testobject id=\"2\" x=\"-9\" f=\"9.1\">elvis</testobject>\n  <testobject id=\"5\" x=\"5\" f=\"5.4\">hello</testobject>\n  <testobject id=\"6\" x=\"9\" f=\"9.9\">bat</testobject>\n</testobjects>"
        );

        // Remove then add: the new object takes the freed slot, so it is written first.
        undomgr.begin_command(59, "Command3").unwrap();
        store.remove(&mut undomgr, Id::new(2)).unwrap();
        store.add(&mut undomgr, &TestObject::new(1, "new", 0.5)).unwrap();
        undomgr.end_command(59).unwrap();
        assert_eq!(store.all_ids().iter().map(|i| i.id).collect::<Vec<_>>(), vec![7, 5, 6]);
        // Undo puts the removed object back into the most recently freed slot.
        undomgr.undo(&mut store).unwrap();
        assert_eq!(store.all_ids().iter().map(|i| i.id).collect::<Vec<_>>(), vec![2, 5, 6]);
    }

    /// A duplicate id is a format error.
    #[test]
    fn load_rejects_duplicate_ids() {
        let mut store: ObjectStore<TestObject> = ObjectStore::new();
        let xml = "<testobjects><testobject id=\"2\" x=\"8\" f=\"9.4\">a</testobject><testobject id=\"2\" x=\"9\" f=\"1\">b</testobject></testobjects>";
        let mut input = XmlInput::from_text(xml, "testfile").unwrap();
        input.read().unwrap();
        let error = store.load(&mut input).unwrap_err();
        assert!(matches!(error, ObjectStoreError::Xml(XmlInputError::FileFormat(_))));
        assert!(error.to_string().contains("Duplicate id '2'"));
    }

    /// `ChangeNum` increases with every change, undo and redo.
    #[test]
    fn change_num_increases() {
        let mut undomgr: UndoMgr<ObjectStore<TestObject>> = UndoMgr::new(5);
        let mut store: ObjectStore<TestObject> = ObjectStore::new();
        let o = TestObject::new(5, "hello", 5.4);
        let mut change = store.change_num();
        undomgr.begin_command(57, "Command1").unwrap();
        store.add(&mut undomgr, &o).unwrap();
        assert!(change < store.change_num());
        change = store.change_num();
        store.remove(&mut undomgr, Id::new(1)).unwrap();
        assert!(change < store.change_num());
        change = store.change_num();
        store.add(&mut undomgr, &o).unwrap();
        assert!(change < store.change_num());
        change = store.change_num();
        store.replace(&mut undomgr, Id::new(2), &o).unwrap();
        assert!(change < store.change_num());
        change = store.change_num();
        undomgr.end_command(57).unwrap();
        undomgr.undo(&mut store).unwrap();
        assert!(change < store.change_num());
        change = store.change_num();
        undomgr.redo(&mut store).unwrap();
        assert!(change < store.change_num());
    }

    /// The `Id` struct: none, equality, text.
    #[test]
    fn id_basics() {
        let a: Id<TestObject> = Id::new(3);
        assert_eq!(a, Id::new(3));
        assert_ne!(a, Id::new(4));
        assert!(Id::<TestObject>::none().is_none());
        assert!(a.is_not_none());
        assert_eq!(a.to_string(), "3");
        assert_eq!(Id::<TestObject>::default(), Id::none());
    }
}
