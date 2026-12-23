use ash::vk;
use winit::raw_window_handle::HasDisplayHandle;

use crate::scene_graph::{self, SceneGraph};

mod objects;
mod task;

pub struct Renderer<'instance_lifetime> {
    scene_graph: scene_graph::SceneGraph,

    color_targets: Vec<objects::Image>,
    gui_target: objects::Image,
    final_image: objects::Image,
    depth_target: objects::Image,

    task: task::Task,
    allocator: objects::Allocator,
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
        let instance = objects::Instance::create(&ash_entry, extensions);
        let mut surface_data =
            objects::SurfaceData::create(&ash_entry, &instance.instance, &window);

        let physical_device_data = objects::PhysicalDeviceData::create(
            &instance.instance,
            &surface_data.surface_loader,
            &surface_data.surface,
        );
        surface_data.populate_data(&physical_device_data.physical_device);

        let (device, graphics_queue, compute_queue, transfer_queue) =
            instance.create_device_and_queues(&physical_device_data);

        let debug_utils = &objects::DebugUtils::create(&instance.instance, &device);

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

        let swapchain_data = objects::SwapchainData::create(
            &instance.instance,
            &device,
            &surface_data,
            &physical_device_data.queue_family_indices,
            debug_utils,
            0,
        );

        let allocator = objects::Allocator::create(
            &instance.instance,
            &device,
            physical_device_data.physical_device,
            vk::API_VERSION_1_3,
        );

        let surface_extent = surface_data.extent();
        let color_targets = vec![allocator.create_image(
            &device,
            vk::Format::R8G8B8A8_UNORM,
            vk::Extent3D {
                width: surface_extent.width,
                height: surface_extent.height,
                depth: 1,
            },
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC,
            debug_utils,
            "color target".to_owned(),
        )];

        let gui_target = allocator.create_image(
            &device,
            vk::Format::R8G8B8A8_UNORM,
            vk::Extent3D {
                width: surface_extent.width,
                height: surface_extent.height,
                depth: 1,
            },
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC,
            debug_utils,
            "gui target".to_owned(),
        );

        let final_image = allocator.create_image(
            &device,
            vk::Format::R8G8B8A8_UNORM,
            vk::Extent3D {
                width: surface_extent.width,
                height: surface_extent.height,
                depth: 1,
            },
            vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            debug_utils,
            "final image".to_owned(),
        );

        let depth_target = allocator.create_image(
            &device,
            vk::Format::D32_SFLOAT,
            vk::Extent3D {
                width: surface_extent.width,
                height: surface_extent.height,
                depth: 1,
            },
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
            debug_utils,
            "depth target".to_owned(),
        );

        let task = task::Task::create(
            &device,
            &instance.instance,
            &allocator,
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
            color_targets,
            gui_target,
            final_image,
            depth_target,
            scene_graph,
        }
    }

    pub fn render(&mut self) {
        let render_area = vk::Rect2D::default().extent(
            self.surface_data
                .capabilities
                .surface_capabilities
                .current_extent,
        );

        self.task.begin(&self.device);
        self.task.begin_render_pass(
            &self.device,
            &self.color_targets,
            &self.depth_target,
            render_area,
        );
        self.task.end_render_pass(&self.device);

        self.task
            .begin_gui_render_pass(&self.device, &self.gui_target, render_area);
        self.task.end_gui_render_pass(&self.device);

        self.task.add_images(
            &self.device,
            &self.color_targets,
            &self.gui_target,
            &self.final_image,
        );

        self.task.blit_image_to_swapchain(
            &self.device,
            &self.swapchain_data,
            self.final_image.image,
            vk::ImageLayout::GENERAL,
            &self.surface_data.extent(),
        );
        self.task.end(&self.device, &self.swapchain_data);
        self.task
            .submit(&self.device, &self.swapchain_data, &[], &[]);
        self.task
            .present(&self.device, &self.swapchain_data, self.graphics_queue);

        self.task.next_frame();
        self.swapchain_data.next_frame();
    }

    pub fn destroy(self) {
        unsafe {
            self.device.device_wait_idle().unwrap();
        }

        self.scene_graph.destroy();

        self.allocator
            .destroy_image(&self.device, self.depth_target);
        self.allocator.destroy_image(&self.device, self.final_image);
        self.allocator.destroy_image(&self.device, self.gui_target);

        for color_target in self.color_targets {
            self.allocator.destroy_image(&self.device, color_target);
        }

        self.task.destroy(&self.device, &self.allocator);
        std::mem::drop(self.allocator);
        self.swapchain_data.destroy(&self.device);

        unsafe {
            self.device.destroy_device(None);
        }
        self.surface_data.destroy();
        self.instance.destroy();
    }
}
