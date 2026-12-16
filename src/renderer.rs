use core::alloc;

use ash::vk;
use vk_mem::Alloc;
use winit::raw_window_handle::HasDisplayHandle;

use crate::scene_graph::{self, SceneGraph};

mod objects;
mod task;

pub struct Renderer<'instance_lifetime> {
    scene_graph: scene_graph::SceneGraph,

    task: task::Task,
    allocator: vk_mem::Allocator,
    swapchain_data: objects::SwapchainData,
    transfer_queue: vk::Queue,
    compute_queue: vk::Queue,
    graphics_queue: vk::Queue,
    device: ash::Device,
    physical_device_data: objects::PhysicalDeviceData<'instance_lifetime>,
    surface_data: objects::SurfaceData<'instance_lifetime>,
    instance: objects::Instance,
    ash_entry: ash::Entry,
}

impl<'instance_lifetime> Renderer<'instance_lifetime> {
    pub fn new(window: &winit::window::Window) -> Self {
        let extensions =
            ash_window::enumerate_required_extensions(window.display_handle().unwrap().as_raw())
                .unwrap();

        let ash_entry = unsafe { ash::Entry::load().unwrap() };
        let instance = objects::Instance::new(&ash_entry, extensions);
        let mut surface_data = objects::SurfaceData::new(&ash_entry, &instance.instance, &window);

        let physical_device_data = objects::PhysicalDeviceData::new(
            &instance.instance,
            &surface_data.surface_loader,
            &surface_data.surface,
        );
        surface_data.populate_data(&physical_device_data.physical_device);

        let (device, graphics_queue, compute_queue, transfer_queue) =
            instance.create_device_and_queues(&physical_device_data);

        let debug_utils = &objects::DebugUtils::new(&instance.instance, &device);

        if cfg!(debug_assertions) {
            debug_utils.set_object_name(instance.instance.handle(), "instance".to_string());
            debug_utils.set_object_name(surface_data.surface, "surface".to_string());
            debug_utils.set_object_name(
                physical_device_data.physical_device,
                "physical device".to_string(),
            );
            debug_utils.set_object_name(device.handle(), "device".to_string());
            debug_utils.set_object_name(graphics_queue, "graphics queue".to_string());
            debug_utils.set_object_name(compute_queue, "compute queue".to_string());
            debug_utils.set_object_name(transfer_queue, "transfer queue".to_string());
        }

        let swapchain_data = objects::SwapchainData::new(
            &instance.instance,
            &device,
            &surface_data,
            &physical_device_data.queue_family_indices,
            debug_utils,
            0,
        );

        let allocator;
        unsafe {
            allocator = vk_mem::Allocator::new(vk_mem::AllocatorCreateInfo::new(
                &instance.instance,
                &device,
                physical_device_data.physical_device,
            ))
            .unwrap();
        }

        let task = task::Task::create(
            &device,
            graphics_queue,
            physical_device_data.graphics_queue_family_index,
            swapchain_data.frames_in_flight as usize,
            debug_utils,
            "Renderer Task".to_string(),
        );

        let scene_graph = SceneGraph::create();

        Self {
            ash_entry,
            instance,
            surface_data,
            physical_device_data,
            swapchain_data,
            allocator,
            transfer_queue,
            compute_queue,
            graphics_queue,
            device,
            task,
            scene_graph,
        }
    }

    pub fn render(&mut self) {
        self.task.begin(&self.device);
        // self.task
            // .begin_render_pass(&self.device, color_targets, depth_target, render_area);
        // self.task.end_render_pass(&self.device);
        self.task.end(&self.device);
        self.task.submit(&self.device, &[], &[]);

        self.task.next_frame();
        self.swapchain_data.next_frame();
    }

    pub fn destroy(self) {
        unsafe {
            self.device.device_wait_idle().unwrap();
        }

        self.task.destroy(&self.device);

        self.swapchain_data.destroy(&self.device);

        unsafe {
            self.device.destroy_device(None);
        }
        self.surface_data.destroy();
        self.instance.destroy();
    }
}
