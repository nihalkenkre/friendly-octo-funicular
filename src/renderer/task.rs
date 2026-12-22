use ash::vk;

use crate::renderer::objects;

mod add_images;

pub struct Task {
    command_pool: vk::CommandPool,
    command_buffers: Vec<vk::CommandBuffer>,
    semaphores: Vec<vk::Semaphore>,
    semaphore_values: Vec<u64>,
    queue: vk::Queue,
    queue_family_index: u32,
    max_frames_in_flight: usize,
    frame_in_flight: usize,

    acq_img_idx: u32,
    add_images: add_images::AddImages,
}

impl Task {
    pub fn create(
        device: &ash::Device,
        instance: &ash::Instance,
        allocator: &objects::Allocator,
        queue: vk::Queue,
        queue_family_index: u32,
        max_frames_in_flight: usize,
        debug_utils: &objects::DebugUtils,
        name: String,
    ) -> Self {
        let semaphore_values = vec![1u64; max_frames_in_flight];

        unsafe {
            let mut sem_tl_ci = vk::SemaphoreTypeCreateInfo::default()
                .initial_value(0)
                .semaphore_type(vk::SemaphoreType::TIMELINE);

            let mut semaphores = vec![];
            for i in 0..max_frames_in_flight {
                let semaphore = device
                    .create_semaphore(
                        &vk::SemaphoreCreateInfo::default().push_next(&mut sem_tl_ci),
                        None,
                    )
                    .unwrap();

                device
                    .signal_semaphore(
                        &vk::SemaphoreSignalInfo::default()
                            .semaphore(semaphore)
                            .value(1),
                    )
                    .unwrap();

                semaphores.push(semaphore);

                if cfg!(debug_assertions) {
                    let name_str = name.clone() + " semaphore " + &i.to_string();
                    debug_utils.set_object_name(semaphore, name_str);
                }
            }

            let command_pool = device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(queue_family_index)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .unwrap();

            if cfg!(debug_assertions) {
                let mut n = name.clone();
                n.push_str(" command pool");
                debug_utils.set_object_name(command_pool, n);
            }

            let command_buffers = device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_buffer_count(max_frames_in_flight as u32)
                        .command_pool(command_pool)
                        .level(vk::CommandBufferLevel::PRIMARY),
                )
                .unwrap();

            if cfg!(debug_assertions) {
                for (i, command_buffer) in command_buffers.iter().enumerate() {
                    let mut n = name.clone();
                    n.push_str(&(" command buffer ".to_owned() + i.to_string().as_str()));
                    debug_utils.set_object_name(*command_buffer, n);
                }
            }

            let add_images = add_images::AddImages::create(device, instance, allocator);
            let frame_in_flight = 0;
            let acq_img_idx = 0;

            Self {
                command_pool,
                command_buffers,
                semaphores,
                semaphore_values,
                queue,
                queue_family_index,
                max_frames_in_flight,
                add_images,
                frame_in_flight,
                acq_img_idx,
            }
        }
    }

    pub fn get_command_buffer(&self) -> vk::CommandBuffer {
        *self.command_buffers.get(self.frame_in_flight).unwrap()
    }

    pub fn get_semaphore_and_value(&self) -> (vk::Semaphore, u64) {
        (
            *self.semaphores.get(self.frame_in_flight).unwrap(),
            *self.semaphore_values.get(self.frame_in_flight).unwrap(),
        )
    }

    fn change_image_layout(
        &self,
        device: &ash::Device,
        image: vk::Image,
        old_layout: vk::ImageLayout,
        new_layout: vk::ImageLayout,
        src_stage_mask: vk::PipelineStageFlags2,
        src_access_mask: vk::AccessFlags2,
        dst_stage_mask: vk::PipelineStageFlags2,
        dst_access_mask: vk::AccessFlags2,
    ) {
        let mut aspect_mask = vk::ImageAspectFlags::COLOR;

        if new_layout == vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL {
            aspect_mask = vk::ImageAspectFlags::DEPTH;
        }

        let image_memory_barriers = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(src_stage_mask)
            .src_access_mask(src_access_mask)
            .dst_stage_mask(dst_stage_mask)
            .dst_access_mask(dst_access_mask)
            .old_layout(old_layout)
            .new_layout(new_layout)
            .image(image)
            .old_layout(old_layout)
            .new_layout(new_layout)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(aspect_mask)
                    .level_count(1)
                    .layer_count(1),
            )];

        let dependency_info =
            vk::DependencyInfo::default().image_memory_barriers(&image_memory_barriers);

        unsafe {
            device.cmd_pipeline_barrier2(self.get_command_buffer(), &dependency_info);
        }
    }

    pub fn begin(&self, device: &ash::Device) {
        let (semaphore, value) = self.get_semaphore_and_value();

        unsafe {
            device
                .wait_semaphores(
                    &vk::SemaphoreWaitInfo::default()
                        .semaphores(&[semaphore])
                        .values(&[value]),
                    u64::MAX,
                )
                .unwrap();

            device
                .begin_command_buffer(
                    self.get_command_buffer(),
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .unwrap();
        }
    }

    pub fn begin_render_pass(
        &self,
        device: &ash::Device,
        color_targets: &[objects::Image],
        depth_target: &objects::Image,
        render_area: vk::Rect2D,
    ) {
        for color_target in color_targets {
            self.change_image_layout(
                device,
                color_target.image,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::GENERAL,
                vk::PipelineStageFlags2::TOP_OF_PIPE,
                vk::AccessFlags2::empty(),
                vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            );
        }

        self.change_image_layout(
            device,
            depth_target.image,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
            vk::PipelineStageFlags2::TOP_OF_PIPE,
            vk::AccessFlags2::empty(),
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE,
        );

        let color_clear_value = vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [
                    rand::random::<f32>(),
                    rand::random::<f32>(),
                    rand::random::<f32>(),
                    1f32,
                ],
            },
        };

        let mut color_attachments = vec![];

        for color_target in color_targets {
            color_attachments.push(
                vk::RenderingAttachmentInfo::default()
                    .image_view(color_target.image_view)
                    .image_layout(vk::ImageLayout::GENERAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(color_clear_value),
            );
        }

        let depth_clear_value = vk::ClearValue {
            depth_stencil: vk::ClearDepthStencilValue {
                depth: 0f32,
                stencil: 0,
            },
        };

        let depth_attachment = &vk::RenderingAttachmentInfo::default()
            .image_view(depth_target.image_view)
            .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(depth_clear_value);

        let rendering_info = vk::RenderingInfo::default()
            .color_attachments(&color_attachments)
            .depth_attachment(depth_attachment)
            .layer_count(1)
            .render_area(render_area);

        unsafe {
            device.cmd_begin_rendering(self.get_command_buffer(), &rendering_info);
        }
    }

    pub fn begin_gui_render_pass(
        &self,
        device: &ash::Device,
        gui_target: &objects::Image,
        render_area: vk::Rect2D,
    ) {
        self.change_image_layout(
            device,
            gui_target.image,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::GENERAL,
            vk::PipelineStageFlags2::TOP_OF_PIPE,
            vk::AccessFlags2::empty(),
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
        );

        let clear_value = vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [0f32, 0f32, 0f32, 0f32],
            },
        };

        let color_attachments = [vk::RenderingAttachmentInfo::default()
            .image_view(gui_target.image_view)
            .image_layout(vk::ImageLayout::GENERAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(clear_value)];

        let rendering_info = vk::RenderingInfo::default()
            .render_area(render_area)
            .layer_count(1)
            .color_attachments(&color_attachments);

        unsafe {
            device.cmd_begin_rendering(self.get_command_buffer(), &rendering_info);
        }
    }

    pub fn render_gui(&self) {}

    pub fn end_gui_render_pass(&self, device: &ash::Device) {
        unsafe {
            device.cmd_end_rendering(self.get_command_buffer());
        }
    }

    pub fn end_render_pass(&self, device: &ash::Device) {
        unsafe {
            device.cmd_end_rendering(self.get_command_buffer());
        }
    }

    pub fn add_images(
        &self,
        device: &ash::Device,
        color_targets: &[objects::Image],
        gui_target: &objects::Image,
        final_image: &objects::Image,
    ) {
    }

    pub fn blit_image_to_swapchain(
        &mut self,
        device: &ash::Device,
        swapchain: &objects::SwapchainData,
        src_image: vk::Image,
        src_image_layout: vk::ImageLayout,
        extent: &vk::Extent2D,
    ) {
        unsafe {
            let acq_wait_sem = swapchain.get_acq_sig_sem();
            let acquire_info = vk::AcquireNextImageInfoKHR::default()
                .semaphore(acq_wait_sem)
                .swapchain(swapchain.swapchain)
                .timeout(u64::MAX)
                .device_mask(1);

            match swapchain.loader.acquire_next_image2(&acquire_info) {
                Ok(id) => {
                    if !id.1 {
                        self.acq_img_idx = id.0;
                    } else {
                        eprintln!("Swapchain in suboptimal");
                        return;
                    }
                }
                Err(err) => {
                    eprintln!("{err}");
                    return;
                }
            }
        }

        self.change_image_layout(
            device,
            src_image,
            src_image_layout,
            src_image_layout,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
            vk::PipelineStageFlags2::BLIT,
            vk::AccessFlags2::TRANSFER_READ,
        );

        self.change_image_layout(
            device,
            swapchain.get_image(self.acq_img_idx),
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::GENERAL,
            vk::PipelineStageFlags2::TOP_OF_PIPE,
            vk::AccessFlags2::empty(),
            vk::PipelineStageFlags2::BLIT,
            vk::AccessFlags2::TRANSFER_WRITE,
        );

        let regions = [vk::ImageBlit2::default()
            .src_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .src_offsets([
                vk::Offset3D::default(),
                vk::Offset3D::default()
                    .x(extent.width as i32)
                    .y(extent.height as i32)
                    .z(1),
            ])
            .dst_subresource(
                vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1),
            )
            .dst_offsets([
                vk::Offset3D::default(),
                vk::Offset3D::default()
                    .x(extent.width as i32)
                    .y(extent.height as i32)
                    .z(1),
            ])];

        let blit_image_info = vk::BlitImageInfo2::default()
            .src_image(src_image)
            .src_image_layout(src_image_layout)
            .dst_image(swapchain.get_image(self.acq_img_idx))
            .dst_image_layout(vk::ImageLayout::GENERAL)
            .regions(&regions);

        unsafe {
            device.cmd_blit_image2(self.get_command_buffer(), &blit_image_info);
        }
    }

    pub fn end(&self, device: &ash::Device, swapchain: &objects::SwapchainData) {
        self.change_image_layout(
            device,
            swapchain.get_image(self.acq_img_idx),
            vk::ImageLayout::GENERAL,
            vk::ImageLayout::PRESENT_SRC_KHR,
            vk::PipelineStageFlags2::BLIT,
            vk::AccessFlags2::TRANSFER_WRITE,
            vk::PipelineStageFlags2::BOTTOM_OF_PIPE,
            vk::AccessFlags2::empty(),
        );

        unsafe {
            device
                .end_command_buffer(*self.command_buffers.get(self.frame_in_flight).unwrap())
                .unwrap();
        }
    }

    fn add_images_destroy(&self) {}

    pub fn submit(
        &self,
        device: &ash::Device,
        swapchain: &objects::SwapchainData,
        wait_sem_infos: &[vk::SemaphoreSubmitInfo],
        sig_sem_infos: &[vk::SemaphoreSubmitInfo],
    ) {
        let (semaphore, value) = self.get_semaphore_and_value();

        let mut wsi = wait_sem_infos.to_vec();
        wsi.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .value(value)
                .stage_mask(vk::PipelineStageFlags2::TOP_OF_PIPE),
        );
        wsi.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(swapchain.get_acq_sig_sem())
                .stage_mask(vk::PipelineStageFlags2::TOP_OF_PIPE),
        );

        let mut ssi = sig_sem_infos.to_vec();
        ssi.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .value(value + 1)
                .stage_mask(vk::PipelineStageFlags2::BLIT),
        );
        ssi.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(swapchain.get_prsnt_wait_sem())
                .stage_mask(vk::PipelineStageFlags2::BOTTOM_OF_PIPE),
        );

        unsafe {
            device
                .queue_submit2(
                    self.queue,
                    &[vk::SubmitInfo2::default()
                        .command_buffer_infos(&[vk::CommandBufferSubmitInfo::default()
                            .command_buffer(self.get_command_buffer())])
                        .wait_semaphore_infos(&wsi)
                        .signal_semaphore_infos(&ssi)],
                    vk::Fence::null(),
                )
                .unwrap();
        }
    }

    pub fn present(
        &self,
        device: &ash::Device,
        swapchain: &objects::SwapchainData,
        queue: vk::Queue,
    ) {
        let (semaphore, value) = self.get_semaphore_and_value();

        let semaphores = [semaphore];
        let values = [value];

        let wait_info = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);

        let wait_semaphores = [swapchain.get_prsnt_wait_sem()];
        let image_indices = [self.acq_img_idx];
        let swapchains = [swapchain.swapchain];

        let present_info = &vk::PresentInfoKHR::default()
            .swapchains(&swapchains)
            .image_indices(&image_indices)
            .wait_semaphores(&wait_semaphores);

        unsafe {
            device.wait_semaphores(&wait_info, u64::MAX).unwrap();
            swapchain
                .loader
                .queue_present(queue, &present_info)
                .unwrap();
        }
    }

    pub fn next_frame(&mut self) {
        self.semaphore_values[self.frame_in_flight] += 1;
        self.frame_in_flight = (self.frame_in_flight + 1) % self.max_frames_in_flight;
    }

    pub fn destroy(self, device: &ash::Device, allocator: &objects::Allocator) {
        self.add_images.destroy(device, allocator);

        unsafe {
            device.destroy_command_pool(self.command_pool, None);

            for sem in self.semaphores.iter() {
                device.destroy_semaphore(*sem, None);
            }
        }
    }
}
