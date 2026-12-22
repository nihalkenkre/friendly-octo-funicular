use std::ffi::CStr;

use ash::vk;

use crate::renderer::objects;

struct PushConstantRange {
    pub image_width: u32,
    pub image_height: u32,
    pub image_count: u32,
}

struct ComputePipelineData {
    buffer: objects::Buffer,
    desc_set_layout_size: vk::DeviceSize,
    desc_bindings_offsets: [u64; 3],
    desc_set_layout: vk::DescriptorSetLayout,
    pipeline_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
}

pub struct AddImages {
    compute_pipeline_data: ComputePipelineData,
    max_color_targets: u8,
}

impl AddImages {
    pub fn create(
        device: &ash::Device,
        instance: &ash::Instance,
        allocator: &objects::Allocator,
    ) -> Self {
        let path = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string()
            + ("/shaders/glsl/add_images.comp.glsl.spv");

        let msg = "Could not read ".to_owned() + &path;
        let spirv_data = std::fs::read(path).expect(&msg);

        let shader_module;
        unsafe {
            shader_module = device
                .create_shader_module(
                    &vk::ShaderModuleCreateInfo::default().code(spirv_data.align_to::<u32>().1),
                    None,
                )
                .unwrap();
        }

        let stage_create_info = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(shader_module)
            .name(CStr::from_bytes_with_nul("main\0".as_bytes()).unwrap());

        let desc_set_layout_size = 0;
        let bindings = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE),
            vk::DescriptorSetLayoutBinding::default()
                .binding(2)
                .descriptor_type(vk::DescriptorType::STORAGE_IMAGE)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE),
        ];
        let binding_flags = [
            vk::DescriptorBindingFlags::empty(),
            vk::DescriptorBindingFlags::empty(),
            vk::DescriptorBindingFlags::PARTIALLY_BOUND
                | vk::DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT,
        ];

        let mut dsl_bf_ci = vk::DescriptorSetLayoutBindingFlagsCreateInfo {
            binding_count: binding_flags.len() as u32,
            p_binding_flags: binding_flags.as_ptr(),
            ..Default::default()
        };

        let dsl_ci = vk::DescriptorSetLayoutCreateInfo::default()
            .push_next(&mut dsl_bf_ci)
            .flags(vk::DescriptorSetLayoutCreateFlags::DESCRIPTOR_BUFFER_EXT)
            .bindings(&bindings);

        let desc_set_layout;
        unsafe {
            desc_set_layout = device.create_descriptor_set_layout(&dsl_ci, None).unwrap();
        }

        let desc_set_layouts = [desc_set_layout];

        let pc_rng = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::COMPUTE)
            .size(size_of::<PushConstantRange>() as u32);
        let pc_rngs = [pc_rng];

        let pl_ci = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(&desc_set_layouts)
            .push_constant_ranges(&pc_rngs);

        let pipeline_layout;
        unsafe {
            pipeline_layout = device.create_pipeline_layout(&pl_ci, None).unwrap();
        }

        let desc_buffer_loader = ash::ext::descriptor_buffer::Device::new(&instance, &device);
        let desc_set_layout_size;
        let desc_bindings_offsets;

        unsafe {
            desc_set_layout_size =
                desc_buffer_loader.get_descriptor_set_layout_size(desc_set_layout);
            desc_bindings_offsets = [
                desc_buffer_loader.get_descriptor_set_layout_binding_offset(desc_set_layout, 0),
                desc_buffer_loader.get_descriptor_set_layout_binding_offset(desc_set_layout, 1),
                desc_buffer_loader.get_descriptor_set_layout_binding_offset(desc_set_layout, 2),
            ]
        }

        let mut pipeline_create_flags = vk::PipelineCreateFlags2CreateInfoKHR::default()
            .flags(vk::PipelineCreateFlags2KHR::DESCRIPTOR_BUFFER_EXT);
        let pipeline_create_info = vk::ComputePipelineCreateInfo::default()
            .push_next(&mut pipeline_create_flags)
            .stage(stage_create_info)
            .layout(pipeline_layout);

        let pipeline;
        unsafe {
            pipeline = device
                .create_compute_pipelines(vk::PipelineCache::null(), &[pipeline_create_info], None)
                .unwrap()[0];
        }

        let compute_pipeline_data = ComputePipelineData {
            buffer: allocator.create_buffer(
                device,
                desc_set_layout_size,
                vk::BufferUsageFlags::RESOURCE_DESCRIPTOR_BUFFER_EXT,
                vk_mem::AllocationCreateFlags::HOST_ACCESS_SEQUENTIAL_WRITE
                    | vk_mem::AllocationCreateFlags::MAPPED,
                "AddImages desc buffer".to_string(),
            ),
            desc_set_layout,
            pipeline_layout,
            pipeline,
            desc_set_layout_size,
            desc_bindings_offsets,
        };

        unsafe {
            device.destroy_shader_module(shader_module, None);
        }

        let max_color_targets = 10;
        Self {
            compute_pipeline_data,
            max_color_targets,
        }
    }

    pub fn execute(&self, device: &ash::Device) {}

    pub fn destroy(self, device: &ash::Device, allocator: &objects::Allocator) {
        allocator.destroy_buffer(self.compute_pipeline_data.buffer);
        unsafe {
            device.destroy_descriptor_set_layout(self.compute_pipeline_data.desc_set_layout, None);
            device.destroy_pipeline_layout(self.compute_pipeline_data.pipeline_layout, None);
            device.destroy_pipeline(self.compute_pipeline_data.pipeline, None);
        }
    }
}
