use btc_ckb_testkit::{mainnet_100801, SpvFixture};
use ckb_bitcoin_spv_verifier::types::{packed as spv, prelude::Entity as SpvEntity};
use ckb_testtool::{
    ckb_script::{ScriptError, TransactionScriptError},
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder},
        packed::*,
        prelude::*,
    },
    context::Context,
};

const MAX_CYCLES: u64 = 100_000_000;

struct Case {
    fixture: SpvFixture,
    dependency: Vec<u8>,
    proof: Vec<u8>,
    dep_index: u32,
    same_instance: bool,
    minimum_depth: u32,
    expected_position: [u32; 3],
}

impl Case {
    fn new(index: u32) -> Self {
        let fixture = mainnet_100801(index);
        Self {
            dependency: fixture.client.as_slice().to_vec(),
            proof: fixture.proof.as_slice().to_vec(),
            fixture,
            dep_index: 1,
            same_instance: true,
            minimum_depth: 2,
            expected_position: [100_801, index, 2],
        }
    }

    fn run(self) -> Result<u64, i8> {
        let bin = std::env::var_os("BTC_CKB_SPV_TEST_ELF")
            .expect("run make check to build the CKB test contract");
        let mut context = Context::default();
        let code = context.deploy_cell(std::fs::read(bin).unwrap().into());
        let instance = Script::new_builder()
            .args(Bytes::from_static(b"instance").pack())
            .build();
        let hash = instance.calc_script_hash();
        let mut args = hash.as_slice().to_vec();
        for field in [
            self.minimum_depth,
            self.expected_position[0],
            self.expected_position[1],
            self.expected_position[2],
        ] {
            args.extend(field.to_le_bytes());
        }
        let lock = context
            .build_script_with_hash_type(&code, ScriptHashType::Data2, args.into())
            .unwrap();
        let input = context.create_cell(
            CellOutput::new_builder()
                .capacity(100_000_000_000u64.pack())
                .lock(lock.clone())
                .build(),
            Bytes::new(),
        );
        let other = Script::new_builder()
            .args(Bytes::from_static(b"other instance").pack())
            .build();
        let mut add_dep = |script: Script, bytes: Bytes| {
            let cell = context.create_cell(
                CellOutput::new_builder()
                    .type_(ScriptOpt::new_builder().set(Some(script)).build())
                    .build(),
                bytes,
            );
            CellDep::new_builder().out_point(cell).build()
        };
        // The Info cell shares the genuine instance type hash.
        let info = add_dep(
            instance.clone(),
            Bytes::copy_from_slice(spv::SpvInfo::default().as_slice()),
        );
        let client = add_dep(
            if self.same_instance { instance } else { other },
            self.dependency.into(),
        );
        let witness = WitnessArgs::new_builder()
            .lock(Some(Bytes::copy_from_slice(&self.dep_index.to_le_bytes())).pack())
            .input_type(Some(Bytes::from(self.fixture.transaction)).pack())
            .output_type(Some(Bytes::from(self.proof)).pack())
            .build();
        let tx = TransactionBuilder::default()
            .input(CellInput::new_builder().previous_output(input).build())
            .output(
                CellOutput::new_builder()
                    .capacity(90_000_000_000u64.pack())
                    .lock(lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .cell_dep(info)
            .cell_dep(client)
            .witness(witness.as_bytes().pack())
            .build();
        let tx = context.complete_tx(tx);
        context.verify_tx(&tx, MAX_CYCLES).map_err(|err| {
            let script = err
                .root_cause()
                .downcast_ref::<TransactionScriptError>()
                .unwrap_or_else(|| panic!("unexpected CKB error: {err}"));
            match script.script_error() {
                ScriptError::ValidationFailure(_, code) => *code,
                other => panic!("unexpected VM error: {other}"),
            }
        })
    }
}

#[test]
fn section_4_1_vm_reads_verified_height_index_and_depth_for_both_transactions() {
    for index in [0, 1] {
        let cycles = Case::new(index).run().unwrap();
        assert!(cycles > 0);
    }
    for field in 0..3 {
        let mut case = Case::new(1);
        case.expected_position[field] += 1;
        assert_eq!(case.run(), Err(20));
    }
}

#[test]
fn section_4_2_vm_binds_the_selected_client_to_the_input_instance() {
    let mut case = Case::new(1);
    case.same_instance = false;
    assert_eq!(case.run(), Err(11));
    let mut case = Case::new(1);
    case.dep_index = 0; // Same type, but the Info data cannot decode as a client.
    assert_eq!(case.run(), Err(12));
    let mut case = Case::new(1);
    case.dep_index = 5;
    assert_eq!(case.run(), Err(10));
}

#[test]
fn section_4_2_vm_verifies_the_submitted_bytes_and_minimum_depth() {
    let mut case = Case::new(1);
    case.minimum_depth = 3;
    assert_eq!(case.run(), Err(15));
    let mut case = Case::new(1);
    *case.fixture.transaction.last_mut().unwrap() ^= 1; // Changed lock time, still valid encoding.
    assert_eq!(case.run(), Err(15));
    let mut case = Case::new(1);
    case.fixture.transaction = vec![0; 64];
    assert_eq!(case.run(), Err(13));
    let mut case = Case::new(1);
    case.proof.pop();
    assert_eq!(case.run(), Err(14));
    let mut case = Case::new(1);
    *case.proof.last_mut().unwrap() ^= 1;
    assert_eq!(case.run(), Err(15));
}
