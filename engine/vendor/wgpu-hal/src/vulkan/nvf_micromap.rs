//! NVForever [fork only: the Vegas Shaders port, nvforever `vegas_ray_maps.rs`]: opacity micromaps
//! (`VK_EXT_opacity_micromap`) on the bottom level structures that wgpu makes.
//!
//! wgpu has no word for them, so what a structure's triangles are to carry is said aside: the caller
//! fills a buffer with the micromap's states, calls [`Device::nvf_next_blas`] and makes one BLAS on the
//! same thread. That BLAS then owns a micromap, which is built in the command that builds the BLAS, just
//! before it. Without the extension, which the device is only made with where the caller asked for it,
//! none of this does anything.

use super::*;
use core::cell::RefCell;
use core::sync::atomic::{AtomicBool, Ordering};
use std::thread_local;

/// What the triangles of the next BLAS carry. Every triangle is split alike, and micromap triangle `i` is
/// the BLAS's triangle `i`. The addresses are the buffer's on the GPU ([`Device::nvf_buffer_address`]); it
/// has to live until the command that builds the BLAS is done.
#[derive(Clone, Copy, Debug)]
pub struct NvfMicromapAsk {
    pub triangles: u32,
    /// Each triangle is split into `4 ^ level`.
    pub level: u32,
    /// The states, four to a byte (a whole byte for level 0), at a multiple of 256.
    pub states: vk::DeviceAddress,
    /// A `VkMicromapTriangleEXT` for each triangle, at a multiple of 256.
    pub array: vk::DeviceAddress,
    /// The micromap triangle of each of the BLAS's, 32 bits each.
    pub index: vk::DeviceAddress,
    /// [`Device::nvf_micromap_sizes`] bytes to work in, at a multiple of 256.
    pub scratch: vk::DeviceAddress,
}

/// A micromap, with the memory it lies in.
pub(super) struct Micromap {
    pub(super) raw: vk::MicromapEXT,
    buffer: vk::Buffer,
    allocation: gpu_allocator::vulkan::Allocation,
    ask: NvfMicromapAsk,
    /// (Boxed: Vulkan is given its place.)
    usage: Box<vk::MicromapUsageEXT>,
    fns: Box<ext::opacity_micromap::Device>,
    built: AtomicBool,
}

impl fmt::Debug for Micromap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Micromap").field("raw", &self.raw).field("ask", &self.ask).finish_non_exhaustive()
    }
}

thread_local! {
    /// The micromap that the next BLAS made on this thread takes.
    static NEXT: RefCell<Option<Micromap>> = const { RefCell::new(None) };
}

fn usage_of(triangles: u32, level: u32) -> vk::MicromapUsageEXT {
    vk::MicromapUsageEXT { count: triangles, subdivision_level: level, format: vk::OpacityMicromapFormatEXT::TYPE_4_STATE.as_raw() as u32 }
}

fn build_info(usage: &vk::MicromapUsageEXT) -> vk::MicromapBuildInfoEXT<'_> {
    vk::MicromapBuildInfoEXT {
        ty: vk::MicromapTypeEXT::OPACITY_MICROMAP,
        flags: vk::BuildMicromapFlagsEXT::PREFER_FAST_TRACE,
        mode: vk::BuildMicromapModeEXT::BUILD,
        usage_counts_count: 1,
        p_usage_counts: usage,
        ..Default::default()
    }
}

impl Micromap {
    /// What says to a geometry of the BLAS that it carries this. It points into `self`.
    pub(super) fn attached(&self) -> Box<vk::AccelerationStructureTrianglesOpacityMicromapEXT<'static>> {
        Box::new(vk::AccelerationStructureTrianglesOpacityMicromapEXT {
            index_type: vk::IndexType::UINT32,
            index_buffer: vk::DeviceOrHostAddressConstKHR { device_address: self.ask.index },
            index_stride: 4,
            base_triangle: 0,
            usage_counts_count: 1,
            p_usage_counts: &*self.usage,
            micromap: self.raw,
            ..Default::default()
        })
    }

    /// Everything before is done, and seen, before anything after. (No stage of its own without
    /// `VK_KHR_synchronization2`'s names, which wgpu does not turn on.)
    fn wait_for_all(device: &ash::Device, cmd: vk::CommandBuffer) {
        let all = vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE;
        let barrier = [vk::MemoryBarrier::default().src_access_mask(all).dst_access_mask(all)];
        unsafe {
            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::ALL_COMMANDS, vk::PipelineStageFlags::ALL_COMMANDS, vk::DependencyFlags::empty(), &barrier, &[], &[]);
        }
    }

    /// Builds it into `cmd` if that is still to be done, its states written by what came before.
    pub(super) fn build(&self, device: &ash::Device, cmd: vk::CommandBuffer) {
        if self.built.swap(true, Ordering::Relaxed) {
            return;
        }
        let mut info = build_info(&self.usage);
        info.dst_micromap = self.raw;
        info.data = vk::DeviceOrHostAddressConstKHR { device_address: self.ask.states };
        info.triangle_array = vk::DeviceOrHostAddressConstKHR { device_address: self.ask.array };
        info.triangle_array_stride = size_of::<vk::MicromapTriangleEXT>() as vk::DeviceSize;
        info.scratch_data = vk::DeviceOrHostAddressKHR { device_address: self.ask.scratch };
        Self::wait_for_all(device, cmd);
        unsafe { (self.fns.fp().cmd_build_micromaps_ext)(cmd, 1, &info) };
        Self::wait_for_all(device, cmd);
    }
}

impl Device {
    /// Whether this device was made with the extension.
    pub fn nvf_has_micromaps(&self) -> bool {
        self.shared.enabled_extensions.contains(&ext::opacity_micromap::NAME) && self.shared.extension_fns.ray_tracing.is_some()
    }

    /// How often a triangle can be split.
    pub fn nvf_micromap_most_level(&self) -> u32 {
        if !self.nvf_has_micromaps() {
            return 0;
        }
        let mut maps = vk::PhysicalDeviceOpacityMicromapPropertiesEXT::default();
        let mut all = vk::PhysicalDeviceProperties2::default().push_next(&mut maps);
        unsafe { self.shared.instance.raw.get_physical_device_properties2(self.shared.physical_device, &mut all) };
        maps.max_opacity4_state_subdivision_level
    }

    fn nvf_micromap_fns(&self) -> ext::opacity_micromap::Device {
        ext::opacity_micromap::Device::new(&self.shared.instance.raw, &self.shared.raw)
    }

    /// The bytes a micromap takes, and those that building it works in.
    pub fn nvf_micromap_sizes(&self, triangles: u32, level: u32) -> (vk::DeviceSize, vk::DeviceSize) {
        if !self.nvf_has_micromaps() {
            return (0, 0);
        }
        let usage = usage_of(triangles, level);
        let mut sizes = vk::MicromapBuildSizesInfoEXT::default();
        unsafe {
            (self.nvf_micromap_fns().fp().get_micromap_build_sizes_ext)(self.shared.raw.handle(), vk::AccelerationStructureBuildTypeKHR::DEVICE, &build_info(&usage), &mut sizes);
        }
        (sizes.micromap_size, sizes.build_scratch_size)
    }

    /// Where a buffer lies on the GPU; 0 without ray tracing. It has to have been made with
    /// `BufferUsages::BLAS_INPUT`.
    pub fn nvf_buffer_address(&self, buffer: &Buffer) -> vk::DeviceAddress {
        self.shared.extension_fns.ray_tracing.as_ref().map_or(0, |fns| unsafe { fns.buffer_device_address.get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(buffer.raw)) })
    }

    /// Gives the next BLAS made on this thread a micromap. Whether there is one to give;
    /// [`Self::nvf_next_blas_done`] has to follow the making of that BLAS either way.
    ///
    /// # Safety
    ///
    /// `ask`'s addresses are inside live buffers of this device as its fields say.
    pub unsafe fn nvf_next_blas(&self, ask: NvfMicromapAsk) -> bool {
        self.nvf_next_blas_done();
        let (size, _) = self.nvf_micromap_sizes(ask.triangles, ask.level);
        if size == 0 {
            return false;
        }
        let made = unsafe { self.nvf_make_micromap(ask, size) };
        let there = made.is_ok();
        if let Err(e) = &made {
            log::warn!("an opacity micromap was not made: {e}");
        }
        NEXT.with(|n| *n.borrow_mut() = made.ok());
        there
    }

    /// Whether the BLAS that was made took its micromap. One that none took is gone.
    pub fn nvf_next_blas_done(&self) -> bool {
        match NEXT.with(|n| n.borrow_mut().take()) {
            Some(left) => {
                unsafe { self.nvf_destroy_micromap(left) };
                false
            }
            None => true,
        }
    }

    unsafe fn nvf_make_micromap(&self, ask: NvfMicromapAsk, size: vk::DeviceSize) -> Result<Micromap, crate::DeviceError> {
        let raw = &self.shared.raw;
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(vk::BufferUsageFlags::MICROMAP_STORAGE_EXT | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        unsafe {
            let buffer = raw.create_buffer(&info, None).map_err(map_host_device_oom_and_ioca_err)?;
            let requirements = raw.get_buffer_memory_requirements(buffer);
            let given = self.budgeted_resource_memory_type_bits(gpu_allocator::MemoryLocation::GpuOnly, &requirements).and_then(|_| {
                Ok(self.mem_allocator.lock().allocate(&gpu_allocator::vulkan::AllocationCreateDesc {
                    name: "opacity micromap",
                    requirements,
                    location: gpu_allocator::MemoryLocation::GpuOnly,
                    linear: true, // Buffers are always linear
                    allocation_scheme: gpu_allocator::vulkan::AllocationScheme::GpuAllocatorManaged,
                })?)
            });
            let allocation = match given {
                Ok(a) => a,
                Err(e) => {
                    raw.destroy_buffer(buffer, None);
                    return Err(e);
                }
            };
            let fns = Box::new(self.nvf_micromap_fns());
            let mut map = vk::MicromapEXT::null();
            let made = raw.bind_buffer_memory(buffer, allocation.memory(), allocation.offset()).and_then(|()| {
                let info = vk::MicromapCreateInfoEXT { buffer, offset: 0, size, ty: vk::MicromapTypeEXT::OPACITY_MICROMAP, ..Default::default() };
                (fns.fp().create_micromap_ext)(raw.handle(), &info, core::ptr::null(), &mut map).result()
            });
            if let Err(e) = made {
                raw.destroy_buffer(buffer, None);
                let _ = self.mem_allocator.lock().free(allocation);
                return Err(map_host_device_oom_and_ioca_err(e));
            }
            Ok(Micromap { raw: map, buffer, allocation, ask, usage: Box::new(usage_of(ask.triangles, ask.level)), fns, built: AtomicBool::new(false) })
        }
    }

    pub(super) unsafe fn nvf_destroy_micromap(&self, map: Micromap) {
        unsafe {
            (map.fns.fp().destroy_micromap_ext)(self.shared.raw.handle(), map.raw, core::ptr::null());
            self.shared.raw.destroy_buffer(map.buffer, None);
        }
        if let Err(e) = self.mem_allocator.lock().free(map.allocation) {
            log::warn!("failed to free an opacity micromap: {e}");
        }
    }

    /// The micromap that waits for the BLAS being made, taken for good.
    pub(super) fn nvf_take_next() -> Option<Micromap> {
        NEXT.with(|n| n.borrow_mut().take())
    }

    /// As [`Micromap::attached`] for the one that waits.
    pub(super) fn nvf_next_attached() -> Option<Box<vk::AccelerationStructureTrianglesOpacityMicromapEXT<'static>>> {
        NEXT.with(|n| n.borrow().as_ref().map(Micromap::attached))
    }
}
