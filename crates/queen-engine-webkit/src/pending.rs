// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dialogs and file choosers that wait for an answer.
//!
//! WebKit raises an exception if its callback is dropped without a call. These
//! types answer "cancel" when they are dropped, so that cannot happen.

use std::path::PathBuf;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_foundation::{NSArray, NSString, NSURL};
use queen_engine::DialogAnswer;

enum DialogBlock {
    Alert(RcBlock<dyn Fn()>),
    Confirm(RcBlock<dyn Fn(Bool)>),
    Prompt(RcBlock<dyn Fn(*mut NSString)>, String),
}

pub struct PendingDialog(Option<DialogBlock>);

impl PendingDialog {
    pub fn alert(block: RcBlock<dyn Fn()>) -> Self {
        Self(Some(DialogBlock::Alert(block)))
    }

    pub fn confirm(block: RcBlock<dyn Fn(Bool)>) -> Self {
        Self(Some(DialogBlock::Confirm(block)))
    }

    pub fn prompt(block: RcBlock<dyn Fn(*mut NSString)>, default: String) -> Self {
        Self(Some(DialogBlock::Prompt(block, default)))
    }

    pub fn answer(mut self, answer: DialogAnswer) {
        self.finish(answer);
    }

    fn finish(&mut self, answer: DialogAnswer) {
        match self.0.take() {
            None => {}
            Some(DialogBlock::Alert(block)) => block.call(()),
            Some(DialogBlock::Confirm(block)) => {
                block.call((Bool::new(answer != DialogAnswer::Cancel),));
            }
            Some(DialogBlock::Prompt(block, default)) => {
                let text = match answer {
                    DialogAnswer::Cancel => None,
                    DialogAnswer::Accept => Some(default),
                    DialogAnswer::AcceptText(text) => Some(text),
                };
                let text = text.map(|text| NSString::from_str(&text));
                let pointer = text.as_ref().map_or(std::ptr::null(), Retained::as_ptr);
                block.call((pointer.cast_mut(),));
            }
        }
    }
}

impl Drop for PendingDialog {
    fn drop(&mut self) {
        self.finish(DialogAnswer::Cancel);
    }
}

pub struct PendingChooser(Option<RcBlock<dyn Fn(*mut NSArray<NSURL>)>>);

impl PendingChooser {
    pub fn new(block: RcBlock<dyn Fn(*mut NSArray<NSURL>)>) -> Self {
        Self(Some(block))
    }

    pub fn answer(mut self, files: &[PathBuf]) {
        self.finish(files);
    }

    fn finish(&mut self, files: &[PathBuf]) {
        let Some(block) = self.0.take() else { return };
        let urls: Vec<_> = files.iter().filter_map(NSURL::from_file_path).collect();
        if urls.is_empty() {
            block.call((std::ptr::null_mut(),));
        } else {
            let array = NSArray::from_retained_slice(&urls);
            block.call((Retained::as_ptr(&array).cast_mut(),));
        }
    }
}

impl Drop for PendingChooser {
    fn drop(&mut self) {
        self.finish(&[]);
    }
}
