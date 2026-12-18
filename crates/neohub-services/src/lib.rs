//! Services catalogue: deployable services, instances and declared capabilities.

mod error;
mod instances;
mod model;
mod service;
mod services;
mod validation;

pub use error::{FieldError, ServicesError};
pub use model::{
    Capability, InstanceFilter, InstanceStatus, NewService, NewServiceInstance, Page, Service,
    ServiceFilter, ServiceInstance, ServiceKind, UpdateService, UpdateServiceInstance,
};
pub use service::ServicesService;
