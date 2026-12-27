//! Free lists for small blocks in front of the allocator of the standard library.
//! A Wasm module has one thread, and its memory never becomes smaller.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::UnsafeCell,
    ptr::null_mut,
};

/// Each block has a multiple of this size.
const STEP: usize = 16;
const CLASSES: usize = 16;
const LARGEST: usize = STEP * CLASSES;
const CHUNK: usize = 64 * 1024;

struct Lists {
    /// The first free block of each size. A free block starts with the address of the next one.
    free: [*mut u8; CLASSES],
    /// The unused part of the current chunk.
    next: *mut u8,
    left: usize,
}
struct SmallBlocks(UnsafeCell<Lists>);
// SAFETY: this allocator exists only in a module with one thread.
unsafe impl Sync for SmallBlocks {}

#[global_allocator]
static BLOCKS: SmallBlocks = SmallBlocks(UnsafeCell::new(Lists {
    free: [null_mut(); CLASSES],
    next: null_mut(),
    left: 0,
}));

fn class(layout: &Layout) -> Option<usize> {
    let small = (1..=LARGEST).contains(&layout.size()) && layout.align() <= STEP;
    small.then(|| (layout.size() - 1) / STEP)
}

// SAFETY: a block goes to the list of its own size, and only a new layout with that size takes it.
unsafe impl GlobalAlloc for SmallBlocks {
    #[inline(never)]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(class) = class(&layout) else {
            return System.alloc(layout);
        };
        let lists = &mut *self.0.get();
        let block = lists.free[class];
        if block.is_null() {
            return new_block(lists, (class + 1) * STEP);
        }
        lists.free[class] = *block.cast::<*mut u8>();
        block
    }
    #[inline(never)]
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let Some(class) = class(&layout) else {
            return System.dealloc(block, layout);
        };
        let lists = &mut *self.0.get();
        *block.cast::<*mut u8>() = lists.free[class];
        lists.free[class] = block;
    }
    unsafe fn realloc(&self, block: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let new = Layout::from_size_align_unchecked(size, layout.align());
        match (class(&layout), class(&new)) {
            (None, None) => System.realloc(block, layout, size),
            (Some(old), Some(new)) if old == new => block,
            _ => {
                let copy = self.alloc(new);
                if !copy.is_null() {
                    block.copy_to_nonoverlapping(copy, layout.size().min(size));
                    self.dealloc(block, layout);
                }
                copy
            }
        }
    }
}

#[cold]
#[inline(never)]
unsafe fn new_block(lists: &mut Lists, size: usize) -> *mut u8 {
    if lists.left < size {
        let chunk = System.alloc(Layout::from_size_align_unchecked(CHUNK, STEP));
        if chunk.is_null() {
            return chunk;
        }
        (lists.next, lists.left) = (chunk, CHUNK);
    }
    let block = lists.next;
    lists.next = block.add(size);
    lists.left -= size;
    block
}
