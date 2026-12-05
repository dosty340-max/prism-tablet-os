//! Memory manager: reads the UEFI memory map, gives the largest free region to
//! the kernel heap. Heap = power-of-two size classes (≤ 4 KiB) with intrusive
//! free lists + an address-ordered, coalescing first-fit list for big blocks.
//! Everything is identity-mapped, so heap memory is also valid DMA memory.
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr::null_mut;

pub struct Stats {
    pub ram_total: u64,
    pub heap_total: u64,
    pub heap_used: u64,
}

const CLASSES: usize = 9; // 16 .. 4096

struct Heap {
    bump: usize,
    end: usize,
    start: usize,
    small: [usize; CLASSES],
    big: usize, // head of free list: [size, next] stored in block
    used: usize,
    ram_total: u64,
}

pub struct Alloc(UnsafeCell<Heap>);
unsafe impl Sync for Alloc {}

#[global_allocator]
pub static HEAP: Alloc = Alloc(UnsafeCell::new(Heap { bump: 0, end: 0, start: 0, small: [0; CLASSES], big: 0, used: 0, ram_total: 0 }));

fn class_of(l: &Layout) -> Option<usize> {
    let s = l.size().max(l.align()).max(16).next_power_of_two();
    if s > 4096 { None } else { Some(s.trailing_zeros() as usize - 4) }
}

impl Heap {
    unsafe fn bump_alloc(&mut self, size: usize, align: usize) -> *mut u8 {
        let a = (self.bump + align - 1) & !(align - 1);
        if a + size > self.end {
            return null_mut();
        }
        // Give the alignment gap back to the big list so it is not lost.
        if a > self.bump && a - self.bump >= 32 {
            unsafe { self.free_big(self.bump, a - self.bump) };
        }
        self.bump = a + size;
        a as *mut u8
    }

    unsafe fn alloc_big(&mut self, size: usize, align: usize) -> *mut u8 {
        unsafe {
            let size = (size + 15) & !15;
            let mut prev = 0usize;
            let mut cur = self.big;
            while cur != 0 {
                let bsize = *(cur as *const usize);
                let next = *((cur + 8) as *const usize);
                let a = (cur + align - 1) & !(align - 1);
                if a + size <= cur + bsize {
                    // unlink
                    if prev == 0 { self.big = next } else { *((prev + 8) as *mut usize) = next }
                    let front = a - cur;
                    let back = cur + bsize - (a + size);
                    if front >= 32 { self.free_big(cur, front) }
                    if back >= 32 { self.free_big(a + size, back) }
                    return a as *mut u8;
                }
                prev = cur;
                cur = next;
            }
            self.bump_alloc(size, align.max(16))
        }
    }

    unsafe fn free_big(&mut self, addr: usize, size: usize) {
        unsafe {
            let mut prev = 0usize;
            let mut cur = self.big;
            while cur != 0 && cur < addr {
                prev = cur;
                cur = *((cur + 8) as *const usize);
            }
            let (mut a, mut s) = (addr, size);
            // merge with next
            if cur != 0 && a + s == cur {
                s += *(cur as *const usize);
                cur = *((cur + 8) as *const usize);
            }
            // merge with prev
            if prev != 0 && prev + *(prev as *const usize) == a {
                a = prev;
                s += *(prev as *const usize);
                *(a as *mut usize) = s;
                *((a + 8) as *mut usize) = cur;
                return;
            }
            *(a as *mut usize) = s;
            *((a + 8) as *mut usize) = cur;
            if prev == 0 { self.big = a } else { *((prev + 8) as *mut usize) = a }
        }
    }
}

unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe {
            let h = &mut *self.0.get();
            let p = match class_of(&l) {
                Some(c) => {
                    let head = h.small[c];
                    if head != 0 {
                        h.small[c] = *(head as *const usize);
                        head as *mut u8
                    } else {
                        let s = 16usize << c;
                        h.bump_alloc(s, s)
                    }
                }
                None => h.alloc_big(l.size(), l.align().max(16)),
            };
            if !p.is_null() {
                h.used += l.size();
            } else {
                log!("heap: out of memory for {} bytes", l.size());
            }
            p
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe {
            let h = &mut *self.0.get();
            h.used -= l.size();
            match class_of(&l) {
                Some(c) => {
                    *(p as *mut usize) = h.small[c];
                    h.small[c] = p as usize;
                }
                None => h.free_big(p as usize, (l.size() + 15) & !15),
            }
        }
    }
}

/// Returns (ram_start, ram_end) for the MMU.
pub unsafe fn init(mmap: *const u8, size: usize, dsz: usize) -> (u64, u64) {
    unsafe {
        let (mut best, mut best_len) = (0u64, 0u64);
        let (mut lo, mut hi, mut total) = (u64::MAX, 0u64, 0u64);
        for i in 0..size / dsz {
            let d = &*(mmap.add(i * dsz) as *const crate::MemDesc);
            let len = d.pages * 4096;
            // 1-4 loader/boot code+data, 7 conventional, 9/10 ACPI: real RAM.
            if matches!(d.ty, 1..=4 | 7 | 9 | 10) {
                total += len;
                lo = lo.min(d.phys);
                hi = hi.max(d.phys + len);
            }
            if d.ty == 7 && len > best_len {
                best = d.phys;
                best_len = len;
            }
        }
        let h = &mut *HEAP.0.get();
        h.start = best as usize;
        h.bump = best as usize;
        h.end = (best + best_len) as usize;
        h.ram_total = total;
        log!("mem: {} MiB RAM, heap {:#x}..{:#x} ({} MiB)", total >> 20, h.start, h.end, best_len >> 20);
        (lo, hi)
    }
}

pub fn stats() -> Stats {
    let h = unsafe { &*HEAP.0.get() };
    Stats { ram_total: h.ram_total, heap_total: (h.end - h.start) as u64, heap_used: h.used as u64 }
}

/// Zeroed, page-aligned allocation that lives forever (DMA rings, framebuffers).
pub fn alloc_pages(bytes: usize) -> *mut u8 {
    unsafe {
        let p = alloc::alloc::alloc_zeroed(Layout::from_size_align(bytes.max(4096), 4096).unwrap());
        assert!(!p.is_null());
        p
    }
}
