//! `IcedTextInputView`: a hidden `UIView` that takes the keyboard's input
//! through `UITextInput`.
#![allow(unsafe_code)]
use super::ime::{Change, Document};
use super::keys;
use super::text_input;

use crate::core::Rectangle;
use crate::core::input_method::{Purpose, Surrounding};
use crate::core::keyboard;
use crate::platform::ime::Edit;

use objc2::Message;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSArray, NSAttributedStringKey, NSComparisonResult, NSDictionary, NSInteger, NSNotFound,
    NSRange, NSSet, NSString,
};
use objc2_ui_kit::{
    NSWritingDirection, UIKey, UIKeyInput, UIKeyboardType, UIPress, UIPressesEvent, UIResponder,
    UIReturnKeyType, UITextAutocapitalizationType, UITextAutocorrectionType,
    UITextInlinePredictionType, UITextInput, UITextInputDelegate, UITextInputStringTokenizer,
    UITextInputTokenizer, UITextInputTraits, UITextLayoutDirection, UITextPosition, UITextRange,
    UITextSelectionRect, UITextSmartDashesType, UITextSmartInsertDeleteType, UITextSmartQuotesType,
    UITextSpellCheckingType, UITextStorageDirection, UIView, UIViewAutoresizing,
};

use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;
use std::ptr::NonNull;

define_class!(
    // SAFETY: `UITextPosition` has no requirements for subclasses.
    #[unsafe(super(UITextPosition, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "IcedTextPosition"]
    #[ivars = usize]
    struct Position;
);

impl Position {
    fn at(mtm: MainThreadMarker, offset: usize) -> Retained<UITextPosition> {
        Retained::into_super(new_object::<Self>(mtm, offset))
    }
}

define_class!(
    // SAFETY: The subclass overrides the abstract `start`, `end` and `isEmpty`.
    #[unsafe(super(UITextRange, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "IcedTextRange"]
    #[ivars = Range<usize>]
    struct TextRange;

    impl TextRange {
        #[unsafe(method(isEmpty))]
        fn is_empty(&self) -> bool {
            self.ivars().is_empty()
        }

        #[unsafe(method_id(start))]
        fn start(&self) -> Retained<UITextPosition> {
            Position::at(self.mtm(), self.ivars().start)
        }

        #[unsafe(method_id(end))]
        fn end(&self) -> Retained<UITextPosition> {
            Position::at(self.mtm(), self.ivars().end)
        }
    }
);

impl TextRange {
    fn of(mtm: MainThreadMarker, range: Range<usize>) -> Retained<UITextRange> {
        Retained::into_super(new_object::<Self>(mtm, range))
    }
}

/// Creates an object of a class whose superclass takes `init`.
fn new_object<T>(mtm: MainThreadMarker, ivars: T::Ivars) -> Retained<T>
where
    T: DefinedClass + MainThreadOnly,
    T::Super: ClassType,
{
    let this = mtm.alloc::<T>().set_ivars(ivars);

    // SAFETY: `Position` and `TextRange` inherit `init` from `NSObject`.
    unsafe { msg_send![super(this), init] }
}

/// The offset of a position this view made.
fn offset(position: &UITextPosition) -> usize {
    position
        .downcast_ref::<Position>()
        .map_or(0, |position| *position.ivars())
}

/// The range of a range this view made.
fn range(range: &UITextRange) -> Range<usize> {
    range
        .downcast_ref::<TextRange>()
        .map_or(0..0, |range| range.ivars().clone())
}

/// The state of an [`IcedTextInputView`].
#[derive(Debug, Default)]
pub struct Ivars {
    document: RefCell<Document>,
    purpose: Cell<Purpose>,
    cursor: Cell<Rectangle>,
    input_delegate: RefCell<Option<Weak<ProtocolObject<dyn UITextInputDelegate>>>>,
    tokenizer: OnceCell<Retained<UITextInputStringTokenizer>>,
    // The releases of the hardware keys iced took, by HID usage.
    presses: RefCell<Vec<(isize, keyboard::Event)>>,
}

define_class!(
    // SAFETY: `UIView` has no requirements for subclasses.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "IcedTextInputView"]
    #[ivars = Ivars]
    pub struct IcedTextInputView;

    impl IcedTextInputView {
        #[unsafe(method(canBecomeFirstResponder))]
        fn can_become_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            // SAFETY: Overrides the method of `UIResponder`.
            let is_resigned: bool = unsafe { msg_send![super(self), resignFirstResponder] };

            if is_resigned {
                text_input::dismiss();
            }

            is_resigned
        }

        #[unsafe(method(pressesBegan:withEvent:))]
        fn presses_began(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if let Some(rest) = self.press(presses) {
                // SAFETY: Overrides the method of `UIResponder`.
                unsafe { msg_send![super(self), pressesBegan: &*rest, withEvent: event] }
            }
        }

        #[unsafe(method(pressesEnded:withEvent:))]
        fn presses_ended(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if let Some(rest) = self.release(presses) {
                // SAFETY: Overrides the method of `UIResponder`.
                unsafe { msg_send![super(self), pressesEnded: &*rest, withEvent: event] }
            }
        }

        #[unsafe(method(pressesCancelled:withEvent:))]
        fn presses_cancelled(&self, presses: &NSSet<UIPress>, event: Option<&UIPressesEvent>) {
            if let Some(rest) = self.release(presses) {
                // SAFETY: Overrides the method of `UIResponder`.
                unsafe { msg_send![super(self), pressesCancelled: &*rest, withEvent: event] }
            }
        }
    }

    unsafe impl NSObjectProtocol for IcedTextInputView {}

    unsafe impl UIKeyInput for IcedTextInputView {
        #[unsafe(method(hasText))]
        fn has_text(&self) -> bool {
            self.ivars().document.borrow().has_text()
        }

        #[unsafe(method(insertText:))]
        fn insert_text(&self, text: &NSString) {
            self.insert(text);
        }

        #[unsafe(method(deleteBackward))]
        fn delete_backward(&self) {
            let edits = self.ivars().document.borrow_mut().delete_backward();

            text_input::edit(edits);
        }
    }

    unsafe impl UITextInputTraits for IcedTextInputView {
        #[unsafe(method(keyboardType))]
        fn keyboard_type(&self) -> UIKeyboardType {
            match self.ivars().purpose.get() {
                Purpose::Normal | Purpose::Secure | Purpose::Terminal => UIKeyboardType::Default,
                Purpose::Email => UIKeyboardType::EmailAddress,
                Purpose::Number => UIKeyboardType::DecimalPad,
                Purpose::Phone => UIKeyboardType::PhonePad,
                Purpose::Url => UIKeyboardType::URL,
            }
        }

        #[unsafe(method(returnKeyType))]
        fn return_key_type(&self) -> UIReturnKeyType {
            UIReturnKeyType::Default
        }

        #[unsafe(method(isSecureTextEntry))]
        fn is_secure_text_entry(&self) -> bool {
            self.ivars().purpose.get() == Purpose::Secure
        }

        #[unsafe(method(autocapitalizationType))]
        fn autocapitalization_type(&self) -> UITextAutocapitalizationType {
            self.prose(UITextAutocapitalizationType::Sentences, UITextAutocapitalizationType::None)
        }

        #[unsafe(method(autocorrectionType))]
        fn autocorrection_type(&self) -> UITextAutocorrectionType {
            self.prose(UITextAutocorrectionType::Default, UITextAutocorrectionType::No)
        }

        #[unsafe(method(spellCheckingType))]
        fn spell_checking_type(&self) -> UITextSpellCheckingType {
            self.prose(UITextSpellCheckingType::Default, UITextSpellCheckingType::No)
        }

        #[unsafe(method(inlinePredictionType))]
        fn inline_prediction_type(&self) -> UITextInlinePredictionType {
            self.prose(UITextInlinePredictionType::Default, UITextInlinePredictionType::No)
        }

        #[unsafe(method(smartQuotesType))]
        fn smart_quotes_type(&self) -> UITextSmartQuotesType {
            self.prose(UITextSmartQuotesType::Default, UITextSmartQuotesType::No)
        }

        #[unsafe(method(smartDashesType))]
        fn smart_dashes_type(&self) -> UITextSmartDashesType {
            self.prose(UITextSmartDashesType::Default, UITextSmartDashesType::No)
        }

        #[unsafe(method(smartInsertDeleteType))]
        fn smart_insert_delete_type(&self) -> UITextSmartInsertDeleteType {
            self.prose(UITextSmartInsertDeleteType::Default, UITextSmartInsertDeleteType::No)
        }
    }

    unsafe impl UITextInput for IcedTextInputView {
        #[unsafe(method_id(textInRange:))]
        fn text_in_range(&self, range: &UITextRange) -> Option<Retained<NSString>> {
            let document = self.ivars().document.borrow();
            let text = document.text(self::range(range));

            // SAFETY: `text` is valid for `text.len()` UTF-16 code units.
            Some(unsafe {
                NSString::initWithCharacters_length(
                    NSString::alloc(),
                    NonNull::from(text).cast(),
                    text.len(),
                )
            })
        }

        #[unsafe(method(replaceRange:withText:))]
        fn replace_range(&self, range: &UITextRange, text: &NSString) {
            let edits = self
                .ivars()
                .document
                .borrow_mut()
                .replace(self::range(range), &text.to_string());

            text_input::edit(edits);
        }

        #[unsafe(method_id(selectedTextRange))]
        fn selected_text_range(&self) -> Option<Retained<UITextRange>> {
            let selection = self.ivars().document.borrow().selection();

            Some(TextRange::of(self.mtm(), selection))
        }

        #[unsafe(method(setSelectedTextRange:))]
        fn set_selected_text_range(&self, range: Option<&UITextRange>) {
            let Some(range) = range else {
                return;
            };

            let edit = self.ivars().document.borrow_mut().select(self::range(range));

            text_input::edit(edit);
        }

        #[unsafe(method_id(markedTextRange))]
        fn marked_text_range(&self) -> Option<Retained<UITextRange>> {
            let marked = self.ivars().document.borrow().marked();

            marked.map(|marked| TextRange::of(self.mtm(), marked))
        }

        #[unsafe(method_id(markedTextStyle))]
        fn marked_text_style(&self) -> Option<Retained<NSDictionary<NSAttributedStringKey, objc2::runtime::AnyObject>>> {
            None
        }

        #[unsafe(method(setMarkedTextStyle:))]
        fn set_marked_text_style(
            &self,
            _style: Option<&NSDictionary<NSAttributedStringKey, objc2::runtime::AnyObject>>,
        ) {
        }

        #[unsafe(method(setMarkedText:selectedRange:))]
        fn set_marked_text(&self, text: Option<&NSString>, selection: NSRange) {
            let text = text.map(NSString::to_string).unwrap_or_default();

            let selection = if selection.location == NSNotFound as usize {
                usize::MAX..usize::MAX
            } else {
                selection.location..selection.location.saturating_add(selection.length)
            };

            let edit = self.ivars().document.borrow_mut().set_marked(&text, selection);

            text_input::edit([edit]);
        }

        #[unsafe(method(unmarkText))]
        fn unmark_text(&self) {
            let edit = self.ivars().document.borrow_mut().unmark();

            text_input::edit(edit);
        }

        #[unsafe(method_id(beginningOfDocument))]
        fn beginning_of_document(&self) -> Retained<UITextPosition> {
            Position::at(self.mtm(), 0)
        }

        #[unsafe(method_id(endOfDocument))]
        fn end_of_document(&self) -> Retained<UITextPosition> {
            Position::at(self.mtm(), self.len())
        }

        #[unsafe(method_id(textRangeFromPosition:toPosition:))]
        fn text_range_from_position(
            &self,
            from: &UITextPosition,
            to: &UITextPosition,
        ) -> Option<Retained<UITextRange>> {
            let (from, to) = (offset(from), offset(to));

            Some(TextRange::of(self.mtm(), from.min(to)..from.max(to)))
        }

        #[unsafe(method_id(positionFromPosition:offset:))]
        fn position_from_position(
            &self,
            position: &UITextPosition,
            delta: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            self.position(position, delta)
        }

        #[unsafe(method_id(positionFromPosition:inDirection:offset:))]
        fn position_from_position_in_direction(
            &self,
            position: &UITextPosition,
            direction: UITextLayoutDirection,
            delta: NSInteger,
        ) -> Option<Retained<UITextPosition>> {
            let delta = match direction {
                UITextLayoutDirection::Left => delta.checked_neg(),
                UITextLayoutDirection::Right => Some(delta),
                // A single line
                _ => None,
            };

            delta.and_then(|delta| self.position(position, delta))
        }

        #[unsafe(method(comparePosition:toPosition:))]
        fn compare_position(&self, position: &UITextPosition, other: &UITextPosition) -> NSComparisonResult {
            offset(position).cmp(&offset(other)).into()
        }

        #[unsafe(method(offsetFromPosition:toPosition:))]
        fn offset_from_position(&self, from: &UITextPosition, to: &UITextPosition) -> NSInteger {
            offset(to) as NSInteger - offset(from) as NSInteger
        }

        #[unsafe(method_id(inputDelegate))]
        fn input_delegate(&self) -> Option<Retained<ProtocolObject<dyn UITextInputDelegate>>> {
            self.ivars().input_delegate.borrow().as_ref().and_then(Weak::load)
        }

        #[unsafe(method(setInputDelegate:))]
        fn set_input_delegate(&self, delegate: Option<&ProtocolObject<dyn UITextInputDelegate>>) {
            *self.ivars().input_delegate.borrow_mut() = delegate.map(Weak::new);
        }

        #[unsafe(method_id(tokenizer))]
        fn tokenizer(&self) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
            let tokenizer = self.ivars().tokenizer.get_or_init(|| {
                let tokenizer = self.mtm().alloc::<UITextInputStringTokenizer>();

                // SAFETY: The tokenizer keeps a weak reference to the view.
                unsafe { UITextInputStringTokenizer::initWithTextInput(tokenizer, self) }
            });

            ProtocolObject::from_retained(tokenizer.clone())
        }

        #[unsafe(method_id(positionWithinRange:farthestInDirection:))]
        fn position_within_range(
            &self,
            range: &UITextRange,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextPosition>> {
            let range = self::range(range);

            let offset = match direction {
                UITextLayoutDirection::Left | UITextLayoutDirection::Up => range.start,
                _ => range.end,
            };

            Some(Position::at(self.mtm(), offset))
        }

        #[unsafe(method_id(characterRangeByExtendingPosition:inDirection:))]
        fn character_range_by_extending_position(
            &self,
            position: &UITextPosition,
            direction: UITextLayoutDirection,
        ) -> Option<Retained<UITextRange>> {
            let offset = offset(position).min(self.len());

            let range = match direction {
                UITextLayoutDirection::Left => offset.saturating_sub(1)..offset,
                UITextLayoutDirection::Right => offset..(offset + 1).min(self.len()),
                _ => offset..offset,
            };

            Some(TextRange::of(self.mtm(), range))
        }

        #[unsafe(method(baseWritingDirectionForPosition:inDirection:))]
        fn base_writing_direction(
            &self,
            _position: &UITextPosition,
            _direction: UITextStorageDirection,
        ) -> NSWritingDirection {
            NSWritingDirection::Natural
        }

        #[unsafe(method(setBaseWritingDirection:forRange:))]
        fn set_base_writing_direction(&self, _direction: NSWritingDirection, _range: &UITextRange) {}

        #[unsafe(method(firstRectForRange:))]
        fn first_rect_for_range(&self, _range: &UITextRange) -> CGRect {
            self.cursor()
        }

        #[unsafe(method(caretRectForPosition:))]
        fn caret_rect_for_position(&self, _position: &UITextPosition) -> CGRect {
            self.cursor()
        }

        #[unsafe(method_id(selectionRectsForRange:))]
        fn selection_rects_for_range(&self, _range: &UITextRange) -> Retained<NSArray<UITextSelectionRect>> {
            NSArray::new()
        }

        #[unsafe(method_id(closestPositionToPoint:))]
        fn closest_position_to_point(&self, _point: CGPoint) -> Option<Retained<UITextPosition>> {
            Some(Position::at(self.mtm(), self.caret()))
        }

        #[unsafe(method_id(closestPositionToPoint:withinRange:))]
        fn closest_position_to_point_within_range(
            &self,
            _point: CGPoint,
            range: &UITextRange,
        ) -> Option<Retained<UITextPosition>> {
            let range = self::range(range);
            Some(Position::at(self.mtm(), self.caret().clamp(range.start, range.end)))
        }

        #[unsafe(method_id(characterRangeAtPoint:))]
        fn character_range_at_point(&self, _point: CGPoint) -> Option<Retained<UITextRange>> {
            None
        }
    }
);

impl IcedTextInputView {
    /// Creates a hidden view that covers `parent`, and adds it to `parent`.
    pub fn new(mtm: MainThreadMarker, parent: &UIView) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(Ivars::default());

        // SAFETY: `initWithFrame:` is the designated initializer of `UIView`.
        let this: Retained<Self> =
            unsafe { msg_send![super(this), initWithFrame: parent.bounds()] };

        this.setHidden(true);
        this.setUserInteractionEnabled(false);
        this.setAutoresizingMask(
            UIViewAutoresizing::FlexibleWidth | UIViewAutoresizing::FlexibleHeight,
        );

        parent.addSubview(&this);

        this
    }

    /// Sets the cursor area, in the coordinates of the parent view.
    pub fn set_cursor(&self, cursor: Rectangle) {
        self.ivars().cursor.set(cursor);
    }

    /// Sets the purpose, which selects the keyboard.
    pub fn set_purpose(&self, purpose: Purpose) {
        if self.ivars().purpose.replace(purpose) != purpose && self.isFirstResponder() {
            self.reloadInputViews();
        }
    }

    /// Shows the keyboard for a newly focused field. Returns whether the
    /// view is first responder.
    pub fn focus(&self) -> bool {
        self.ivars().document.borrow_mut().clear();

        self.becomeFirstResponder()
    }

    /// Drops the marked text, telling UIKit.
    pub fn end_composition(&self) {
        if self.ivars().document.borrow().marked().is_some() {
            self.change(Change::Text, Document::clear);
        }
    }

    /// Adopts iced's surrounding text, telling UIKit what changed.
    pub fn sync(&self, surrounding: Option<&Surrounding>) {
        let (document, change) = self.ivars().document.borrow().synced(surrounding);

        self.change(change, |current| *current = document);
    }

    /// Changes the document from iced's side, telling UIKit around it.
    fn change(&self, change: Change, apply: impl FnOnce(&mut Document)) {
        type Notify =
            fn(&ProtocolObject<dyn UITextInputDelegate>, Option<&ProtocolObject<dyn UITextInput>>);

        let (will, did): (Notify, Notify) = match change {
            Change::None => {
                apply(&mut self.ivars().document.borrow_mut());
                return;
            }
            Change::Selection => (
                |delegate, input| delegate.selectionWillChange(input),
                |delegate, input| delegate.selectionDidChange(input),
            ),
            Change::Text => (
                |delegate, input| delegate.textWillChange(input),
                |delegate, input| delegate.textDidChange(input),
            ),
        };

        let delegate = self
            .ivars()
            .input_delegate
            .borrow()
            .as_ref()
            .and_then(Weak::load);
        let this = Some(ProtocolObject::from_ref(self));

        if let Some(delegate) = &delegate {
            will(delegate, this);
        }

        apply(&mut self.ivars().document.borrow_mut());

        if let Some(delegate) = &delegate {
            did(delegate, this);
        }
    }

    /// Hides the keyboard of an unfocused field, also one that winit's view,
    /// the parent, shows through `UIKeyInput`: iced never uses that one.
    pub fn unfocus(&self) {
        if self.isFirstResponder() {
            self.ivars().document.borrow_mut().clear();

            let _ = self.resignFirstResponder();
        }

        if let Some(parent) = self.superview() {
            resign_keyboard(&parent);
        }
    }

    /// Takes the hardware keys that UIKit's text input ignores, such as
    /// arrows and shortcuts. Returns the other presses.
    fn press(&self, presses: &NSSet<UIPress>) -> Option<Retained<NSSet<UIPress>>> {
        // A composition takes every key.
        if self.ivars().document.borrow().marked().is_some() {
            return Some(presses.retain());
        }

        self.split(presses, |usage, key| {
            let press = keys::press(usage, key.modifierFlags().0, || {
                key.charactersIgnoringModifiers().to_string()
            })?;

            self.ivars()
                .presses
                .borrow_mut()
                .push((usage, press.released()));

            Some(press.pressed())
        })
    }

    /// Releases the hardware keys that iced took. Returns the other presses.
    fn release(&self, presses: &NSSet<UIPress>) -> Option<Retained<NSSet<UIPress>>> {
        if self.ivars().presses.borrow().is_empty() {
            return Some(presses.retain());
        }

        self.split(presses, |usage, _| {
            let mut taken = self.ivars().presses.borrow_mut();
            let index = taken.iter().position(|(taken, _)| *taken == usage)?;

            Some(taken.swap_remove(index).1)
        })
    }

    /// Sends iced the key events of `take`, and returns the presses it
    /// leaves.
    fn split(
        &self,
        presses: &NSSet<UIPress>,
        mut take: impl FnMut(isize, &UIKey) -> Option<keyboard::Event>,
    ) -> Option<Retained<NSSet<UIPress>>> {
        let mut edits = Vec::new();
        let mut rest = Vec::new();

        for press in presses {
            match press
                .key(self.mtm())
                .and_then(|key| take(key.keyCode().0, &key))
            {
                Some(event) => edits.push(Edit::Keyboard(event)),
                None => rest.push(press),
            }
        }

        if edits.is_empty() {
            return Some(presses.retain());
        }

        text_input::edit(edits);

        (!rest.is_empty()).then(|| NSSet::from_retained_slice(&rest))
    }

    fn insert(&self, text: &NSString) {
        let edits = self.ivars().document.borrow_mut().insert(text.to_string());

        text_input::edit(edits);
    }

    fn position(
        &self,
        position: &UITextPosition,
        delta: isize,
    ) -> Option<Retained<UITextPosition>> {
        let offset = offset(position).checked_add_signed(delta)?;

        (offset <= self.len()).then(|| Position::at(self.mtm(), offset))
    }

    fn caret(&self) -> usize {
        self.ivars().document.borrow().selection().end
    }

    fn len(&self) -> usize {
        self.ivars().document.borrow().len()
    }

    fn cursor(&self) -> CGRect {
        let cursor = self.ivars().cursor.get();

        CGRect::new(
            CGPoint::new(cursor.x.into(), cursor.y.into()),
            CGSize::new(cursor.width.into(), cursor.height.into()),
        )
    }

    /// Picks `prose` for fields of prose, which get suggestions and
    /// corrections, or `other`.
    fn prose<T>(&self, prose: T, other: T) -> T {
        if self.ivars().purpose.get() == Purpose::Normal {
            prose
        } else {
            other
        }
    }
}

/// Hides the keyboard that winit's view shows as first responder: it adopts
/// `UIKeyInput`, which iced never uses.
pub fn resign_keyboard(winit_view: &UIView) {
    if winit_view.isFirstResponder() {
        log::debug!("Resigning winit's view, which held the keyboard");

        let _ = winit_view.resignFirstResponder();
    }
}
