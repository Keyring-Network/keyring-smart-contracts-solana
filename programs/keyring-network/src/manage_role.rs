use crate::common::error::KeyringError;
use crate::common::types::Role;
use crate::common::types::DEFAULT_ADMIN_ROLE;
use anchor_lang::prelude::*;
use anchor_lang::Accounts;

#[event]
pub struct RoleManaged {
    role: [u8; 32],
    user: Pubkey,
    has_role: bool,
}

#[derive(Accounts)]
#[instruction(role_identifier: [u8; 32], user: Pubkey, has_role: bool)]
pub struct ManageRole<'info> {
    #[account(
        seeds = [DEFAULT_ADMIN_ROLE.as_ref(), signer.key().to_bytes().as_ref()],
        bump
    )]
    pub default_admin_role: Account<'info, Role>,
    #[account(
        init_if_needed,
        payer = signer,
        space = 8 + Role::MAX_SIZE,
        seeds = [role_identifier.as_ref(), user.to_bytes().as_ref()],
        bump
    )]
    role: Account<'info, Role>,
    #[account(mut)]
    pub signer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

pub fn do_manage_role(
    ctx: Context<ManageRole>,
    role_identifier: [u8; 32],
    user: Pubkey,
    has_role: bool,
) -> Result<()> {
    if !ctx.accounts.default_admin_role.has_role {
        return Err(error!(KeyringError::ErrCallerDoesNotHaveRole));
    }

    if role_identifier == DEFAULT_ADMIN_ROLE && user == ctx.accounts.signer.key() && !has_role {
        return Err(error!(KeyringError::ErrCannotRevokeOwnAdminRole));
    }

    ctx.accounts.role.has_role = has_role;

    emit!(RoleManaged {
        role: role_identifier,
        user,
        has_role
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::types::{BLACKLIST_MANAGER_ROLE, KEY_MANAGER_ROLE, OPERATOR_ROLE};
    use anchor_lang::solana_program::system_program;

    fn serialize_role(has_role: bool) -> Vec<u8> {
        let mut data = vec![0u8; 8 + Role::MAX_SIZE];
        let mut slice = data.as_mut_slice();
        Role { has_role }
            .try_serialize(&mut slice)
            .expect("Role serialization should succeed");
        data
    }

    fn run_manage_role(
        signer_key: Pubkey,
        caller_is_admin: bool,
        role_identifier: [u8; 32],
        target_user: Pubkey,
        target_initial_has_role: bool,
        new_has_role: bool,
    ) -> (Result<()>, bool) {
        let (admin_pda, admin_bump) = Pubkey::find_program_address(
            &[DEFAULT_ADMIN_ROLE.as_ref(), signer_key.to_bytes().as_ref()],
            &crate::ID,
        );
        let (target_pda, target_bump) = Pubkey::find_program_address(
            &[role_identifier.as_ref(), target_user.to_bytes().as_ref()],
            &crate::ID,
        );

        let mut admin_lamports = 1_000_000u64;
        let mut admin_data = serialize_role(caller_is_admin);
        let admin_info = AccountInfo::new(
            &admin_pda,
            false,
            false,
            &mut admin_lamports,
            &mut admin_data,
            &crate::ID,
            false,
            0,
        );

        let mut target_lamports = 1_000_000u64;
        let mut target_data = serialize_role(target_initial_has_role);
        let target_info = AccountInfo::new(
            &target_pda,
            false,
            true,
            &mut target_lamports,
            &mut target_data,
            &crate::ID,
            false,
            0,
        );

        let mut signer_lamports = 1_000_000u64;
        let mut signer_data = vec![];
        let signer_info = AccountInfo::new(
            &signer_key,
            true,
            true,
            &mut signer_lamports,
            &mut signer_data,
            &system_program::ID,
            false,
            0,
        );

        let mut system_lamports = 1u64;
        let mut system_data = vec![];
        let system_info = AccountInfo::new(
            &system_program::ID,
            false,
            false,
            &mut system_lamports,
            &mut system_data,
            &system_program::ID,
            true,
            0,
        );

        let mut accounts = ManageRole {
            default_admin_role: Account::try_from(&admin_info)
                .expect("default_admin_role account should deserialize"),
            role: Account::try_from(&target_info).expect("role account should deserialize"),
            signer: Signer::try_from(&signer_info).expect("signer should deserialize"),
            system_program: Program::try_from(&system_info)
                .expect("system_program should deserialize"),
        };

        let bumps = ManageRoleBumps {
            default_admin_role: admin_bump,
            role: target_bump,
        };
        let ctx = Context::new(&crate::ID, &mut accounts, &[], bumps);
        let result = do_manage_role(ctx, role_identifier, target_user, new_has_role);
        let final_has_role = accounts.role.has_role;

        (result, final_has_role)
    }

    #[test]
    fn non_admin_cannot_revoke_any_role() {
        let attacker = Pubkey::new_unique();
        let victim_admin = Pubkey::new_unique();

        // Attacker attempting to revoke an admin's DEFAULT_ADMIN_ROLE
        let (res, final_state) = run_manage_role(
            attacker,
            false,
            DEFAULT_ADMIN_ROLE,
            victim_admin,
            true,
            false,
        );
        assert_eq!(
            res.unwrap_err(),
            error!(KeyringError::ErrCallerDoesNotHaveRole)
        );
        assert!(final_state);

        // Non-admin attempting to revoke their own non-admin role
        for role_id in [KEY_MANAGER_ROLE, BLACKLIST_MANAGER_ROLE, OPERATOR_ROLE] {
            let (res, final_state) =
                run_manage_role(attacker, false, role_id, attacker, true, false);
            assert_eq!(
                res.unwrap_err(),
                error!(KeyringError::ErrCallerDoesNotHaveRole)
            );
            assert!(final_state);
        }
    }

    #[test]
    fn non_admin_cannot_grant_any_role() {
        let attacker = Pubkey::new_unique();

        for role_id in [
            DEFAULT_ADMIN_ROLE,
            KEY_MANAGER_ROLE,
            BLACKLIST_MANAGER_ROLE,
            OPERATOR_ROLE,
        ] {
            let (res, final_state) =
                run_manage_role(attacker, false, role_id, attacker, false, true);
            assert_eq!(
                res.unwrap_err(),
                error!(KeyringError::ErrCallerDoesNotHaveRole)
            );
            assert!(!final_state);
        }
    }

    #[test]
    fn admin_can_grant_and_revoke_non_admin_roles() {
        let admin = Pubkey::new_unique();
        let operator = Pubkey::new_unique();

        for role_id in [KEY_MANAGER_ROLE, BLACKLIST_MANAGER_ROLE, OPERATOR_ROLE] {
            let (grant_res, granted) = run_manage_role(admin, true, role_id, operator, false, true);
            assert!(grant_res.is_ok());
            assert!(granted);

            let (revoke_res, revoked) =
                run_manage_role(admin, true, role_id, operator, true, false);
            assert!(revoke_res.is_ok());
            assert!(!revoked);
        }
    }

    #[test]
    fn admin_can_manage_other_admin_but_cannot_self_revoke() {
        let admin = Pubkey::new_unique();
        let other_admin = Pubkey::new_unique();

        // Grant DEFAULT_ADMIN_ROLE to another user
        let (grant_res, granted) =
            run_manage_role(admin, true, DEFAULT_ADMIN_ROLE, other_admin, false, true);
        assert!(grant_res.is_ok());
        assert!(granted);

        // Revoke DEFAULT_ADMIN_ROLE from another user
        let (revoke_other_res, revoked_other) =
            run_manage_role(admin, true, DEFAULT_ADMIN_ROLE, other_admin, true, false);
        assert!(revoke_other_res.is_ok());
        assert!(!revoked_other);

        // Self-revoking DEFAULT_ADMIN_ROLE is rejected
        let (self_revoke_res, self_state) =
            run_manage_role(admin, true, DEFAULT_ADMIN_ROLE, admin, true, false);
        assert_eq!(
            self_revoke_res.unwrap_err(),
            error!(KeyringError::ErrCannotRevokeOwnAdminRole)
        );
        assert!(self_state);
    }
}
