use super::unsafe_config;
use anyhow::{Context, Result};
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::null_mut;

type Bool = i32;
type Dword = u32;
type Handle = *mut c_void;
type Sid = *mut c_void;

const FALSE: Bool = 0;
const TOKEN_QUERY: Dword = 0x0008;
const TOKEN_USER_CLASS: i32 = 1;
const ACL_REVISION: Dword = 2;
const ACL_SIZE_INFORMATION_CLASS: i32 = 2;
const SECURITY_DESCRIPTOR_REVISION: Dword = 1;
const SE_FILE_OBJECT: i32 = 1;
const OWNER_SECURITY_INFORMATION: Dword = 0x0000_0001;
const DACL_SECURITY_INFORMATION: Dword = 0x0000_0004;
const PROTECTED_DACL_SECURITY_INFORMATION: Dword = 0x8000_0000;
#[cfg(test)]
const UNPROTECTED_DACL_SECURITY_INFORMATION: Dword = 0x2000_0000;
const SE_DACL_PROTECTED: u16 = 0x1000;
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;
const ACCESS_DENIED_ACE_TYPE: u8 = 1;
const ACCESS_DENIED_OBJECT_ACE_TYPE: u8 = 6;
const ACCESS_DENIED_CALLBACK_ACE_TYPE: u8 = 10;
const ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE: u8 = 12;
const OBJECT_INHERIT_ACE: u8 = 0x01;
const CONTAINER_INHERIT_ACE: u8 = 0x02;
const INHERIT_ONLY_ACE: u8 = 0x08;
const INHERITED_ACE: u8 = 0x10;
const WIN_LOCAL_SYSTEM_SID: i32 = 22;
const WIN_BUILTIN_ADMINISTRATORS_SID: i32 = 26;
const DELETE: Dword = 0x0001_0000;
const READ_CONTROL: Dword = 0x0002_0000;
const WRITE_DAC: Dword = 0x0004_0000;
const WRITE_OWNER: Dword = 0x0008_0000;
const GENERIC_ALL: Dword = 0x1000_0000;
const GENERIC_WRITE: Dword = 0x4000_0000;
const FILE_WRITE_DATA: Dword = 0x0000_0002;
const FILE_APPEND_DATA: Dword = 0x0000_0004;
const FILE_WRITE_EA: Dword = 0x0000_0010;
const FILE_DELETE_CHILD: Dword = 0x0000_0040;
const FILE_READ_ATTRIBUTES: Dword = 0x0000_0080;
const FILE_WRITE_ATTRIBUTES: Dword = 0x0000_0100;
const FILE_ALL_ACCESS: Dword = 0x001f_01ff;
const FILE_SHARE_READ: Dword = 0x0000_0001;
const FILE_SHARE_WRITE: Dword = 0x0000_0002;
const FILE_SHARE_DELETE: Dword = 0x0000_0004;
const FILE_ATTRIBUTE_DIRECTORY: Dword = 0x0000_0010;
const FILE_ATTRIBUTE_REPARSE_POINT: Dword = 0x0000_0400;
const FILE_FLAG_OPEN_REPARSE_POINT: Dword = 0x0020_0000;
const FILE_FLAG_BACKUP_SEMANTICS: Dword = 0x0200_0000;
const FILE_STANDARD_INFO_CLASS: i32 = 1;
const FILE_ATTRIBUTE_TAG_INFO_CLASS: i32 = 9;
const ERROR_ALREADY_EXISTS: i32 = 183;

#[repr(C)]
struct SidAndAttributes {
    sid: Sid,
    _attributes: Dword,
}

#[repr(C)]
struct SidIdentifierAuthority {
    value: [u8; 6],
}

#[repr(C)]
struct TokenUser {
    user: SidAndAttributes,
}

#[repr(C)]
struct Acl {
    _acl_revision: u8,
    _sbz1: u8,
    _acl_size: u16,
    _ace_count: u16,
    _sbz2: u16,
}

#[repr(C)]
struct AclSizeInformation {
    ace_count: Dword,
    _acl_bytes_in_use: Dword,
    _acl_bytes_free: Dword,
}

#[repr(C)]
struct AceHeader {
    ace_type: u8,
    ace_flags: u8,
    ace_size: u16,
}

#[repr(C)]
struct AccessAllowedAce {
    _header: AceHeader,
    mask: Dword,
    sid_start: Dword,
}

#[repr(C)]
struct SecurityDescriptor {
    _revision: u8,
    _sbz1: u8,
    _control: u16,
    _owner: Sid,
    _group: Sid,
    _sacl: *mut Acl,
    _dacl: *mut Acl,
}

#[repr(C)]
struct SecurityAttributes {
    _length: Dword,
    _security_descriptor: *mut c_void,
    _inherit_handle: Bool,
}

#[repr(C)]
struct FileAttributeTagInfo {
    file_attributes: Dword,
    _reparse_tag: Dword,
}

#[repr(C)]
struct FileStandardInfo {
    _allocation_size: i64,
    _end_of_file: i64,
    number_of_links: Dword,
    delete_pending: u8,
    directory: u8,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    #[link_name = "OpenProcessToken"]
    fn open_process_token(process: Handle, access: Dword, token: *mut Handle) -> Bool;
    #[link_name = "GetTokenInformation"]
    fn get_token_information(
        token: Handle,
        information_class: i32,
        information: *mut c_void,
        information_length: Dword,
        return_length: *mut Dword,
    ) -> Bool;
    #[link_name = "GetLengthSid"]
    fn get_length_sid(sid: Sid) -> Dword;
    #[link_name = "IsValidSid"]
    fn is_valid_sid(sid: Sid) -> Bool;
    #[link_name = "EqualSid"]
    fn equal_sid(left: Sid, right: Sid) -> Bool;
    #[link_name = "IsWellKnownSid"]
    fn is_well_known_sid(sid: Sid, sid_type: i32) -> Bool;
    #[link_name = "GetSidIdentifierAuthority"]
    fn get_sid_identifier_authority(sid: Sid) -> *mut SidIdentifierAuthority;
    #[link_name = "GetSidSubAuthorityCount"]
    fn get_sid_sub_authority_count(sid: Sid) -> *mut u8;
    #[link_name = "GetSidSubAuthority"]
    fn get_sid_sub_authority(sid: Sid, index: Dword) -> *mut Dword;
    #[link_name = "InitializeAcl"]
    fn initialize_acl(acl: *mut Acl, length: Dword, revision: Dword) -> Bool;
    #[link_name = "AddAccessAllowedAceEx"]
    fn add_access_allowed_ace_ex(
        acl: *mut Acl,
        revision: Dword,
        flags: Dword,
        access_mask: Dword,
        sid: Sid,
    ) -> Bool;
    #[link_name = "InitializeSecurityDescriptor"]
    fn initialize_security_descriptor(
        descriptor: *mut c_void,
        revision: Dword,
    ) -> Bool;
    #[link_name = "SetSecurityDescriptorOwner"]
    fn set_security_descriptor_owner(
        descriptor: *mut c_void,
        owner: Sid,
        owner_defaulted: Bool,
    ) -> Bool;
    #[link_name = "SetSecurityDescriptorDacl"]
    fn set_security_descriptor_dacl(
        descriptor: *mut c_void,
        dacl_present: Bool,
        dacl: *mut Acl,
        dacl_defaulted: Bool,
    ) -> Bool;
    #[link_name = "SetSecurityDescriptorControl"]
    fn set_security_descriptor_control(
        descriptor: *mut c_void,
        control_bits: u16,
        control: u16,
    ) -> Bool;
    #[link_name = "GetSecurityDescriptorControl"]
    fn get_security_descriptor_control(
        descriptor: *mut c_void,
        control: *mut u16,
        revision: *mut Dword,
    ) -> Bool;
    #[link_name = "GetSecurityInfo"]
    fn get_security_info(
        handle: Handle,
        object_type: i32,
        security_information: Dword,
        owner: *mut Sid,
        group: *mut Sid,
        dacl: *mut *mut Acl,
        sacl: *mut *mut Acl,
        descriptor: *mut *mut c_void,
    ) -> Dword;
    #[link_name = "SetSecurityInfo"]
    fn set_security_info(
        handle: Handle,
        object_type: i32,
        security_information: Dword,
        owner: Sid,
        group: Sid,
        dacl: *mut Acl,
        sacl: *mut Acl,
    ) -> Dword;
    #[link_name = "GetAclInformation"]
    fn get_acl_information(
        acl: *const Acl,
        information: *mut c_void,
        information_length: Dword,
        information_class: i32,
    ) -> Bool;
    #[link_name = "GetAce"]
    fn get_ace(acl: *const Acl, index: Dword, ace: *mut *mut c_void) -> Bool;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    #[link_name = "GetCurrentProcess"]
    fn get_current_process() -> Handle;
    #[link_name = "CloseHandle"]
    fn close_handle(handle: Handle) -> Bool;
    #[link_name = "LocalFree"]
    fn local_free(memory: *mut c_void) -> *mut c_void;
    #[link_name = "CreateDirectoryW"]
    fn create_directory(path: *const u16, attributes: *mut SecurityAttributes) -> Bool;
    #[link_name = "GetFileInformationByHandleEx"]
    fn get_file_information_by_handle_ex(
        handle: Handle,
        information_class: i32,
        information: *mut c_void,
        information_size: Dword,
    ) -> Bool;
}

struct OwnedHandle(Handle);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe {
            close_handle(self.0);
        }
    }
}

struct LocalMemory(*mut c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                local_free(self.0);
            }
        }
    }
}

fn aligned_buffer(bytes: usize) -> Vec<usize> {
    vec![0; bytes.div_ceil(size_of::<usize>())]
}

struct CurrentUser {
    token_user: Vec<usize>,
}

impl CurrentUser {
    fn load() -> Result<Self> {
        let mut token = null_mut();
        if unsafe { open_process_token(get_current_process(), TOKEN_QUERY, &mut token) } == FALSE {
            return Err(std::io::Error::last_os_error().into());
        }
        let token = OwnedHandle(token);
        let mut needed = 0;
        unsafe {
            get_token_information(
                token.0,
                TOKEN_USER_CLASS,
                null_mut(),
                0,
                &mut needed,
            );
        }
        if needed == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let mut token_user = aligned_buffer(needed as usize);
        if unsafe {
            get_token_information(
                token.0,
                TOKEN_USER_CLASS,
                token_user.as_mut_ptr().cast(),
                needed,
                &mut needed,
            )
        } == FALSE
        {
            return Err(std::io::Error::last_os_error().into());
        }
        let user = Self { token_user };
        if unsafe { is_valid_sid(user.sid()) } == FALSE {
            return Err(unsafe_config());
        }
        Ok(user)
    }

    fn sid(&self) -> Sid {
        unsafe { (*(self.token_user.as_ptr() as *const TokenUser)).user.sid }
    }
}

struct PrivateDescriptor {
    descriptor: Box<SecurityDescriptor>,
    acl_storage: Vec<usize>,
}

impl PrivateDescriptor {
    fn new(user: &CurrentUser, directory: bool) -> Result<Self> {
        let sid_length = unsafe { get_length_sid(user.sid()) } as usize;
        if sid_length == 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let acl_length = size_of::<Acl>() + size_of::<AccessAllowedAce>() - size_of::<Dword>()
            + sid_length;
        let mut acl_storage = aligned_buffer(acl_length);
        let acl = acl_storage.as_mut_ptr().cast::<Acl>();
        if unsafe { initialize_acl(acl, acl_length as Dword, ACL_REVISION) } == FALSE {
            return Err(std::io::Error::last_os_error().into());
        }
        let inheritance = if directory {
            Dword::from(OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE)
        } else {
            0
        };
        if unsafe {
            add_access_allowed_ace_ex(
                acl,
                ACL_REVISION,
                inheritance,
                FILE_ALL_ACCESS,
                user.sid(),
            )
        } == FALSE
        {
            return Err(std::io::Error::last_os_error().into());
        }

        let mut descriptor = Box::new(unsafe { zeroed::<SecurityDescriptor>() });
        let descriptor_pointer = (&mut *descriptor as *mut SecurityDescriptor).cast();
        if unsafe {
            initialize_security_descriptor(descriptor_pointer, SECURITY_DESCRIPTOR_REVISION)
        } == FALSE
            || unsafe { set_security_descriptor_owner(descriptor_pointer, user.sid(), FALSE) }
                == FALSE
            || unsafe { set_security_descriptor_dacl(descriptor_pointer, 1, acl, FALSE) } == FALSE
            || unsafe {
                set_security_descriptor_control(
                    descriptor_pointer,
                    SE_DACL_PROTECTED,
                    SE_DACL_PROTECTED,
                )
            } == FALSE
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(Self {
            descriptor,
            acl_storage,
        })
    }

    fn descriptor(&mut self) -> *mut c_void {
        (&mut *self.descriptor as *mut SecurityDescriptor).cast()
    }

    fn acl(&mut self) -> *mut Acl {
        self.acl_storage.as_mut_ptr().cast()
    }
}

#[derive(Clone, Copy)]
enum AclMode {
    Root,
    Container,
    MutableFile,
    Private,
}

fn raw_handle(file: &File) -> Handle {
    file.as_raw_handle().cast()
}

fn trusted_sid(sid: Sid, user: &CurrentUser) -> bool {
    unsafe {
        equal_sid(sid, user.sid()) != FALSE
            || is_well_known_sid(sid, WIN_LOCAL_SYSTEM_SID) != FALSE
            || is_well_known_sid(sid, WIN_BUILTIN_ADMINISTRATORS_SID) != FALSE
            || is_nt_service_sid(sid)
    }
}

unsafe fn is_nt_service_sid(sid: Sid) -> bool {
    let authority = unsafe { get_sid_identifier_authority(sid) };
    let count = unsafe { get_sid_sub_authority_count(sid) };
    if authority.is_null() || count.is_null() || unsafe { *count } == 0 {
        return false;
    }
    unsafe {
        (*authority).value == [0, 0, 0, 0, 0, 5] && *get_sid_sub_authority(sid, 0) == 80
    }
}

fn unsafe_access(mask: Dword, mode: AclMode) -> bool {
    let ownership = DELETE | WRITE_DAC | WRITE_OWNER | GENERIC_WRITE | GENERIC_ALL;
    let metadata = FILE_WRITE_EA | FILE_WRITE_ATTRIBUTES;
    match mode {
        // A volume or share root cannot itself be replaced with a reparse point.
        // Child components are checked with Container before they are trusted.
        AclMode::Root => mask & (ownership | metadata | FILE_DELETE_CHILD) != 0,
        AclMode::Container => {
            mask & (ownership
                | metadata
                | FILE_DELETE_CHILD
                | FILE_WRITE_DATA
                | FILE_APPEND_DATA)
                != 0
        }
        AclMode::MutableFile => {
            mask & (ownership | metadata | FILE_WRITE_DATA | FILE_APPEND_DATA) != 0
        }
        AclMode::Private => mask != 0,
    }
}

fn inspect_object(file: &File, directory: bool) -> Result<()> {
    let mut attributes = unsafe { zeroed::<FileAttributeTagInfo>() };
    if unsafe {
        get_file_information_by_handle_ex(
            raw_handle(file),
            FILE_ATTRIBUTE_TAG_INFO_CLASS,
            (&mut attributes as *mut FileAttributeTagInfo).cast(),
            size_of::<FileAttributeTagInfo>() as Dword,
        )
    } == FALSE
    {
        return Err(std::io::Error::last_os_error().into());
    }
    if attributes.file_attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (attributes.file_attributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
    {
        return Err(unsafe_config());
    }

    let mut standard = unsafe { zeroed::<FileStandardInfo>() };
    if unsafe {
        get_file_information_by_handle_ex(
            raw_handle(file),
            FILE_STANDARD_INFO_CLASS,
            (&mut standard as *mut FileStandardInfo).cast(),
            size_of::<FileStandardInfo>() as Dword,
        )
    } == FALSE
    {
        return Err(std::io::Error::last_os_error().into());
    }
    if standard.delete_pending != 0
        || (standard.directory != 0) != directory
        || (!directory && standard.number_of_links != 1)
    {
        return Err(unsafe_config());
    }
    Ok(())
}

fn inspect_security(
    file: &File,
    user: &CurrentUser,
    owner_must_be_user: bool,
    mode: AclMode,
    canonical: bool,
    directory: bool,
) -> Result<()> {
    let mut owner = null_mut();
    let mut dacl = null_mut();
    let mut descriptor = null_mut();
    let status = unsafe {
        get_security_info(
            raw_handle(file),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    let _descriptor = LocalMemory(descriptor);
    if descriptor.is_null()
        || owner.is_null()
        || dacl.is_null()
        || unsafe { is_valid_sid(owner) } == FALSE
    {
        return Err(unsafe_config());
    }
    let owner_is_user = unsafe { equal_sid(owner, user.sid()) } != FALSE;
    if (owner_must_be_user && !owner_is_user)
        || (!owner_must_be_user && !trusted_sid(owner, user))
    {
        return Err(unsafe_config());
    }

    let mut control = 0;
    let mut revision = 0;
    if unsafe { get_security_descriptor_control(descriptor, &mut control, &mut revision) }
        == FALSE
    {
        return Err(std::io::Error::last_os_error().into());
    }
    if canonical && control & SE_DACL_PROTECTED == 0 {
        return Err(unsafe_config());
    }

    let mut information = unsafe { zeroed::<AclSizeInformation>() };
    if unsafe {
        get_acl_information(
            dacl,
            (&mut information as *mut AclSizeInformation).cast(),
            size_of::<AclSizeInformation>() as Dword,
            ACL_SIZE_INFORMATION_CLASS,
        )
    } == FALSE
    {
        return Err(std::io::Error::last_os_error().into());
    }
    if canonical && information.ace_count != 1 {
        return Err(unsafe_config());
    }

    for index in 0..information.ace_count {
        let mut raw_ace = null_mut();
        if unsafe { get_ace(dacl, index, &mut raw_ace) } == FALSE || raw_ace.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let header = unsafe { &*(raw_ace as *const AceHeader) };
        if header.ace_size as usize < size_of::<AccessAllowedAce>() {
            return Err(unsafe_config());
        }
        if canonical {
            if header.ace_type != ACCESS_ALLOWED_ACE_TYPE
                || header.ace_flags & INHERITED_ACE != 0
                || header.ace_flags
                    != if directory {
                        OBJECT_INHERIT_ACE | CONTAINER_INHERIT_ACE
                    } else {
                        0
                    }
            {
                return Err(unsafe_config());
            }
        } else if matches!(
            header.ace_type,
            ACCESS_DENIED_ACE_TYPE
                | ACCESS_DENIED_OBJECT_ACE_TYPE
                | ACCESS_DENIED_CALLBACK_ACE_TYPE
                | ACCESS_DENIED_CALLBACK_OBJECT_ACE_TYPE
        ) {
            continue;
        } else if header.ace_type != ACCESS_ALLOWED_ACE_TYPE {
            return Err(unsafe_config());
        }

        let ace = unsafe { &*(raw_ace as *const AccessAllowedAce) };
        let sid = (&ace.sid_start as *const Dword).cast_mut().cast();
        if unsafe { is_valid_sid(sid) } == FALSE {
            return Err(unsafe_config());
        }
        let user_ace = unsafe { equal_sid(sid, user.sid()) } != FALSE;
        if canonical {
            if !user_ace || ace.mask & FILE_ALL_ACCESS != FILE_ALL_ACCESS {
                return Err(unsafe_config());
            }
        } else if !trusted_sid(sid, user)
            && header.ace_flags & INHERIT_ONLY_ACE == 0
            && unsafe_access(ace.mask, mode)
        {
            return Err(unsafe_config());
        }
    }
    Ok(())
}

fn validate_directory(
    file: &File,
    user: &CurrentUser,
    owner_must_be_user: bool,
    mode: AclMode,
    canonical: bool,
) -> Result<()> {
    inspect_object(file, true)?;
    inspect_security(
        file,
        user,
        owner_must_be_user,
        mode,
        canonical,
        true,
    )
}

fn validate_regular_file(
    file: &File,
    user: &CurrentUser,
    private: bool,
    canonical: bool,
) -> Result<()> {
    inspect_object(file, false)?;
    inspect_security(
        file,
        user,
        true,
        if private {
            AclMode::Private
        } else {
            AclMode::MutableFile
        },
        canonical,
        false,
    )
}

fn protect(file: &File, user: &CurrentUser, directory: bool) -> Result<()> {
    let mut descriptor = PrivateDescriptor::new(user, directory)?;
    let status = unsafe {
        set_security_info(
            raw_handle(file),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            descriptor.acl(),
            null_mut(),
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    Ok(())
}

fn wide_path(path: &Path) -> Result<Vec<u16>> {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(unsafe_config());
    }
    wide.push(0);
    Ok(wide)
}

fn create_private_directory(path: &Path, user: &CurrentUser) -> Result<bool> {
    let path = wide_path(path)?;
    let mut descriptor = PrivateDescriptor::new(user, true)?;
    let mut attributes = SecurityAttributes {
        _length: size_of::<SecurityAttributes>() as Dword,
        _security_descriptor: descriptor.descriptor(),
        _inherit_handle: FALSE,
    };
    if unsafe { create_directory(path.as_ptr(), &mut attributes) } != FALSE {
        return Ok(true);
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_ALREADY_EXISTS) {
        return Ok(false);
    }
    Err(error.into())
}

fn open_directory(path: &Path, write_dacl: bool) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    options.access_mode(
        FILE_READ_ATTRIBUTES | READ_CONTROL | if write_dacl { WRITE_DAC } else { 0 },
    );
    options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS);
    Ok(options.open(path)?)
}

fn open_security_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    options.access_mode(FILE_READ_ATTRIBUTES | READ_CONTROL | WRITE_DAC);
    options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE);
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    Ok(options.open(path)?)
}

pub(super) fn parent(path: &Path, create: bool) -> Result<bool> {
    let parent = path.parent().context("Configuration path has no parent")?;
    let parent = std::path::absolute(parent)?;
    let user = CurrentUser::load()?;
    for component in parent.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if component.as_os_str().is_empty() {
            continue;
        }
        let immediate = component == parent;
        let (directory, created) = match open_directory(component, false) {
            Ok(directory) => (directory, false),
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
            {
                if !create {
                    return Ok(false);
                }
                let containing_path = component
                    .parent()
                    .context("Configuration path has no parent")?;
                let containing_directory = open_directory(containing_path, false)?;
                validate_directory(
                    &containing_directory,
                    &user,
                    false,
                    AclMode::Container,
                    false,
                )?;
                let created = create_private_directory(component, &user)?;
                (open_directory(component, false)?, created)
            }
            Err(error) => return Err(error),
        };

        validate_directory(
            &directory,
            &user,
            immediate || created,
            if immediate || component.parent().is_some() {
                AclMode::Container
            } else {
                AclMode::Root
            },
            false,
        )?;
        if created {
            validate_directory(&directory, &user, true, AclMode::Private, true)?;
        } else if immediate && create {
            drop(directory);
            let directory = open_directory(component, true)?;
            validate_directory(&directory, &user, true, AclMode::Container, false)?;
            protect(&directory, &user, true)?;
            validate_directory(&directory, &user, true, AclMode::Private, true)?;
        }
    }
    Ok(true)
}

pub(super) fn options(options: &mut OpenOptions) {
    options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
}

pub(super) fn validate_file(file: &File, private: bool) -> Result<()> {
    let user = CurrentUser::load()?;
    validate_regular_file(file, &user, private, false)
}

pub(super) fn prepare_file(path: &Path, file: &File, private: bool) -> Result<()> {
    let user = CurrentUser::load()?;
    validate_regular_file(file, &user, private, false)?;
    let security_file = open_security_file(path)?;
    validate_regular_file(&security_file, &user, private, false)?;
    protect(&security_file, &user, false)?;
    validate_regular_file(&security_file, &user, true, true)?;
    validate_regular_file(file, &user, true, true)
}

#[cfg(test)]
pub(super) fn validate_canonical_file(path: &Path) -> Result<()> {
    let file = OpenOptions::new().read(true).open(path)?;
    let user = CurrentUser::load()?;
    validate_regular_file(&file, &user, true, true)
}

#[cfg(test)]
pub(super) fn validate_canonical_directory(path: &Path) -> Result<()> {
    let directory = open_directory(path, false)?;
    let user = CurrentUser::load()?;
    validate_directory(&directory, &user, true, AclMode::Private, true)
}

#[cfg(test)]
fn remove_dacl(file: &File) -> Result<()> {
    let status = unsafe {
        set_security_info(
            raw_handle(file),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | UNPROTECTED_DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn make_permissive_directory(path: &Path) -> Result<()> {
    remove_dacl(&open_directory(path, true)?)
}

#[cfg(test)]
pub(super) fn make_permissive_file(path: &Path) -> Result<()> {
    remove_dacl(&open_security_file(path)?)
}
