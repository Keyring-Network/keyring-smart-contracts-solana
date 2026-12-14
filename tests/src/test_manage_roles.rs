use crate::common::{generate_random_chain_id, init_program};
use anchor_client::anchor_lang::prelude::System;
use anchor_client::anchor_lang::Id;
use anchor_client::solana_client::rpc_client::RpcClient;
use anchor_client::solana_sdk::instruction::InstructionError;
use anchor_client::solana_sdk::native_token::LAMPORTS_PER_SOL;
use anchor_client::solana_sdk::pubkey::Pubkey;
use anchor_client::solana_sdk::signature::Keypair;
use anchor_client::solana_sdk::signer::Signer;
use anchor_client::solana_sdk::transaction::TransactionError;
use anchor_client::{
    solana_sdk::commitment_config::CommitmentConfig, Client, ClientError, Cluster,
};
use keyring_network::common::error::KeyringError;
use keyring_network::common::types::{
    Role, BLACKLIST_MANAGER_ROLE, DEFAULT_ADMIN_ROLE, KEY_MANAGER_ROLE, OPERATOR_ROLE,
};
use keyring_network::ID as program_id;
use rand::rngs::OsRng;

fn assert_keyring_error(err: ClientError, expected: KeyringError) {
    let expected_code: u32 = expected.into();
    match err {
        ClientError::SolanaClientError(client_err) => {
            assert_eq!(
                client_err.get_transaction_error(),
                Some(TransactionError::InstructionError(
                    0,
                    InstructionError::Custom(expected_code)
                )),
                "Expected KeyringError code {expected_code}, got: {client_err:?}"
            );
        }
        other => panic!("Expected SolanaClientError with code {expected_code}, got: {other:?}"),
    }
}

#[test]
fn test_manage_roles() {
    let anchor_rpc_client = RpcClient::new(Cluster::Localnet.url());

    let payer = Keypair::new();
    anchor_rpc_client
        .request_airdrop(&payer.pubkey(), 10000 * LAMPORTS_PER_SOL)
        .unwrap();

    let client = Client::new_with_options(Cluster::Localnet, &payer, CommitmentConfig::confirmed());
    let program = client.program(program_id).unwrap();

    // Let's fund new admin
    let new_admin = Keypair::new();
    let rpc = program.rpc();
    rpc.request_airdrop(&new_admin.pubkey(), 10 * LAMPORTS_PER_SOL)
        .unwrap();

    let client2 =
        Client::new_with_options(Cluster::Localnet, &new_admin, CommitmentConfig::confirmed());
    let program2 = client2.program(program_id).unwrap();

    let mut rng = OsRng::default();
    let chain_id = generate_random_chain_id(&mut rng);
    let (_, _, default_admin_role_pubkey) = init_program(&program, &payer, chain_id);
    let (default_admin_role_account_for_new_admin, _) = Pubkey::find_program_address(
        &[
            DEFAULT_ADMIN_ROLE.as_ref(),
            new_admin.pubkey().to_bytes().as_ref(),
        ],
        &program.id(),
    );
    let (key_manager_role_account_for_new_admin, _) = Pubkey::find_program_address(
        &[
            KEY_MANAGER_ROLE.as_ref(),
            new_admin.pubkey().to_bytes().as_ref(),
        ],
        &program.id(),
    );
    let (blacklist_manager_role_account_for_new_admin, _) = Pubkey::find_program_address(
        &[
            BLACKLIST_MANAGER_ROLE.as_ref(),
            new_admin.pubkey().to_bytes().as_ref(),
        ],
        &program.id(),
    );
    let (operator_role_account_for_new_admin, _) = Pubkey::find_program_address(
        &[
            OPERATOR_ROLE.as_ref(),
            new_admin.pubkey().to_bytes().as_ref(),
        ],
        &program.id(),
    );

    // Non admin should not be able to manage roles
    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_account_for_new_admin,
            role: default_admin_role_account_for_new_admin,
            signer: new_admin.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: DEFAULT_ADMIN_ROLE,
            user: new_admin.pubkey(),
            has_role: true,
        })
        .payer(&new_admin)
        .send()
        .expect_err("Non admin must not be able to manage roles");

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: default_admin_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: DEFAULT_ADMIN_ROLE,
            user: new_admin.pubkey(),
            has_role: true,
        })
        .send()
        .expect("Current admin must be able to grant admin role");

    let role_account_data: Role = program
        .account(default_admin_role_account_for_new_admin.clone())
        .expect("Default admin role account must exist after granting role");
    assert_eq!(role_account_data.has_role, true);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: key_manager_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: KEY_MANAGER_ROLE,
            user: new_admin.pubkey(),
            has_role: true,
        })
        .send()
        .expect("Current admin must be able to grant key manager role");

    let role_account_data: Role = program
        .account(key_manager_role_account_for_new_admin.clone())
        .expect("Key manager role account must exist after granting role");
    assert_eq!(role_account_data.has_role, true);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: blacklist_manager_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: BLACKLIST_MANAGER_ROLE,
            user: new_admin.pubkey(),
            has_role: true,
        })
        .send()
        .expect("Current admin must be able to grant blacklist manager role");

    let role_account_data: Role = program
        .account(blacklist_manager_role_account_for_new_admin.clone())
        .expect("Blacklist manager role account must exist after granting role");
    assert_eq!(role_account_data.has_role, true);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: operator_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: OPERATOR_ROLE,
            user: new_admin.pubkey(),
            has_role: true,
        })
        .send()
        .expect("Current admin must be able to grant operator role");

    let role_account_data: Role = program
        .account(operator_role_account_for_new_admin.clone())
        .expect("Operator role account must exist after granting role");
    assert_eq!(role_account_data.has_role, true);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: default_admin_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: DEFAULT_ADMIN_ROLE,
            user: new_admin.pubkey(),
            has_role: false,
        })
        .send()
        .expect("Current admin must be able to revoke admin role");

    let role_account_data: Role = program
        .account(default_admin_role_account_for_new_admin.clone())
        .expect("Default admin role account must exist event after revoking role");
    assert_eq!(role_account_data.has_role, false);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: key_manager_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: KEY_MANAGER_ROLE,
            user: new_admin.pubkey(),
            has_role: false,
        })
        .send()
        .expect("Current admin must be able to revoke key manager role");

    let role_account_data: Role = program
        .account(key_manager_role_account_for_new_admin.clone())
        .expect("Key manager role account must exist event after revoking role");
    assert_eq!(role_account_data.has_role, false);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: blacklist_manager_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: BLACKLIST_MANAGER_ROLE,
            user: new_admin.pubkey(),
            has_role: false,
        })
        .send()
        .expect("Current admin must be able to revoke blacklist manager role");

    let role_account_data: Role = program
        .account(blacklist_manager_role_account_for_new_admin.clone())
        .expect("Blacklist manager role account must exist even after revoking role");
    assert_eq!(role_account_data.has_role, false);

    program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: operator_role_account_for_new_admin,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: OPERATOR_ROLE,
            user: new_admin.pubkey(),
            has_role: false,
        })
        .send()
        .expect("Current admin must be able to revoke operator role");

    let role_account_data: Role = program
        .account(operator_role_account_for_new_admin.clone())
        .expect("Operator role account must exist even after revoking role");
    assert_eq!(role_account_data.has_role, false);

    ////////////////////////////////////////////////////////////////////////////////////////////////
    // Re-grant non-admin roles to new_admin (who no longer holds DEFAULT_ADMIN_ROLE) so we can
    // verify non-admins cannot grant or revoke any roles, including their own or an admin's role.

    for (role_id, role_pda) in [
        (KEY_MANAGER_ROLE, key_manager_role_account_for_new_admin),
        (
            BLACKLIST_MANAGER_ROLE,
            blacklist_manager_role_account_for_new_admin,
        ),
        (OPERATOR_ROLE, operator_role_account_for_new_admin),
    ] {
        program
            .request()
            .accounts(keyring_network::accounts::ManageRole {
                default_admin_role: default_admin_role_pubkey,
                role: role_pda,
                signer: payer.pubkey(),
                system_program: System::id(),
            })
            .args(keyring_network::instruction::ManageRoles {
                role: role_id,
                user: new_admin.pubkey(),
                has_role: true,
            })
            .send()
            .expect("Current admin must be able to re-grant non-admin role");
    }

    // Non-admin caller must fail with ErrCallerDoesNotHaveRole when attempting to revoke
    // the active admin's DEFAULT_ADMIN_ROLE.
    let err = program2
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_account_for_new_admin,
            role: default_admin_role_pubkey,
            signer: new_admin.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: DEFAULT_ADMIN_ROLE,
            user: payer.pubkey(),
            has_role: false,
        })
        .send()
        .expect_err("Non-admin must not be able to revoke an admin's DEFAULT_ADMIN_ROLE");
    assert_keyring_error(err, KeyringError::ErrCallerDoesNotHaveRole);

    let admin_role_data: Role = program
        .account(default_admin_role_pubkey)
        .expect("Admin role account must still exist");
    assert!(admin_role_data.has_role);

    // Non-admin caller must fail with ErrCallerDoesNotHaveRole when attempting to revoke
    // any non-admin role (has_role = false).
    for (role_id, role_pda) in [
        (KEY_MANAGER_ROLE, key_manager_role_account_for_new_admin),
        (
            BLACKLIST_MANAGER_ROLE,
            blacklist_manager_role_account_for_new_admin,
        ),
        (OPERATOR_ROLE, operator_role_account_for_new_admin),
    ] {
        let err = program2
            .request()
            .accounts(keyring_network::accounts::ManageRole {
                default_admin_role: default_admin_role_account_for_new_admin,
                role: role_pda,
                signer: new_admin.pubkey(),
                system_program: System::id(),
            })
            .args(keyring_network::instruction::ManageRoles {
                role: role_id,
                user: new_admin.pubkey(),
                has_role: false,
            })
            .send()
            .expect_err("Non-admin must not be able to revoke roles");
        assert_keyring_error(err, KeyringError::ErrCallerDoesNotHaveRole);

        let role_account_data: Role = program2
            .account(role_pda)
            .expect("Role account must still exist");
        assert!(role_account_data.has_role);
    }

    // Non-admin caller with an initialized (false) default_admin_role PDA must fail with
    // ErrCallerDoesNotHaveRole when attempting to grant a role (has_role = true).
    let err = program2
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_account_for_new_admin,
            role: default_admin_role_account_for_new_admin,
            signer: new_admin.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: DEFAULT_ADMIN_ROLE,
            user: new_admin.pubkey(),
            has_role: true,
        })
        .send()
        .expect_err("Non-admin must not be able to grant roles");
    assert_keyring_error(err, KeyringError::ErrCallerDoesNotHaveRole);

    // Admin must not be able to self-revoke DEFAULT_ADMIN_ROLE.
    let err = program
        .request()
        .accounts(keyring_network::accounts::ManageRole {
            default_admin_role: default_admin_role_pubkey,
            role: default_admin_role_pubkey,
            signer: payer.pubkey(),
            system_program: System::id(),
        })
        .args(keyring_network::instruction::ManageRoles {
            role: DEFAULT_ADMIN_ROLE,
            user: payer.pubkey(),
            has_role: false,
        })
        .send()
        .expect_err("Admin must not be able to self-revoke DEFAULT_ADMIN_ROLE");
    assert_keyring_error(err, KeyringError::ErrCannotRevokeOwnAdminRole);

    let admin_role_data: Role = program
        .account(default_admin_role_pubkey)
        .expect("Admin role account must still exist");
    assert!(admin_role_data.has_role);

    // Admin revoking the re-granted non-admin roles succeeds cleanly.
    for (role_id, role_pda) in [
        (KEY_MANAGER_ROLE, key_manager_role_account_for_new_admin),
        (
            BLACKLIST_MANAGER_ROLE,
            blacklist_manager_role_account_for_new_admin,
        ),
        (OPERATOR_ROLE, operator_role_account_for_new_admin),
    ] {
        program
            .request()
            .accounts(keyring_network::accounts::ManageRole {
                default_admin_role: default_admin_role_pubkey,
                role: role_pda,
                signer: payer.pubkey(),
                system_program: System::id(),
            })
            .args(keyring_network::instruction::ManageRoles {
                role: role_id,
                user: new_admin.pubkey(),
                has_role: false,
            })
            .send()
            .expect("Current admin must be able to revoke non-admin role");

        let role_account_data: Role = program
            .account(role_pda)
            .expect("Role account must exist after revoking role");
        assert!(!role_account_data.has_role);
    }
}
