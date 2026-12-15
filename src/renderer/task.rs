use ash::vk;

use crate::renderer::objects;

pub struct Task {
    command_pool: vk::CommandPool,
    command_buffers: Vec<vk::CommandBuffer>,
    semaphores: Vec<vk::Semaphore>,
    semaphore_values: Vec<u64>,
    queue: vk::Queue,
    queue_family_index: u32,
    max_frames_in_flight: usize,
    current_index: usize,
}

impl Task {
    pub fn create(
        device: &ash::Device,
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

            Self {
                command_pool,
                command_buffers,
                semaphores,
                semaphore_values,
                queue,
                queue_family_index,
                max_frames_in_flight,
                current_index: 0,
            }
        }
    }

    pub fn get_command_buffer(&self) -> vk::CommandBuffer {
        *self.command_buffers.get(self.current_index).unwrap()
    }

    pub fn get_semaphore_and_value(&self) -> (vk::Semaphore, u64) {
        (
            *self.semaphores.get(self.current_index).unwrap(),
            *self.semaphore_values.get(self.current_index).unwrap(),
        )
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

    pub fn begin_render_pass(&self, device: &ash::Device, color_targets: &[objects::Image],) {}

    pub fn end(&self, device: &ash::Device) {
        unsafe {
            device
                .end_command_buffer(*self.command_buffers.get(self.current_index).unwrap())
                .unwrap();
        }
    }

    pub fn submit(
        &self,
        device: &ash::Device,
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

        let mut ssi = sig_sem_infos.to_vec();
        ssi.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(semaphore)
                .value(value + 1)
                .stage_mask(vk::PipelineStageFlags2::BLIT),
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

    pub fn next_frame(&mut self) {
        self.semaphore_values[self.current_index] += 1;
        self.current_index = (self.current_index + 1) % self.max_frames_in_flight;
    }

    pub fn destroy(&self, device: &ash::Device) {
        unsafe {
            device.destroy_command_pool(self.command_pool, None);

            for sem in self.semaphores.iter() {
                device.destroy_semaphore(*sem, None);
            }
        }
    }
}
