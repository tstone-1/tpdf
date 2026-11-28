//! `pkcs12.rs` against files the system's `openssl` writes: modern (PBES2 with
//! AES, a SHA-256 MAC) and legacy (RC2 certificates, a triple-DES key, a SHA-1
//! MAC), P-256 and P-384, a chain, RSA, a wrong password and missing key material.

use std::path::Path;
use std::process::Command;

use super::*;

/// Each test owns its key material until the guard drops.
fn workspace() -> Option<tempfile::TempDir> {
    let dir = tempfile::tempdir().expect("temporary certificate directory");
    match Command::new("openssl")
        .arg("version")
        .current_dir(dir.path())
        .output()
    {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            println!("[SKIP] openssl is not installed");
            None
        }
        output => {
            let output = output.expect("start openssl");
            assert!(
                output.status.success(),
                "openssl version {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            Some(dir)
        }
    }
}

fn openssl(dir: &Path, args: &[&str]) {
    let output = Command::new("openssl")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("start openssl");
    assert!(
        output.status.success(),
        "openssl {} {}: {}",
        args[0],
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A self-signed certificate and key in `dir`, as `cert.pem` and `key.pem`.
fn self_signed(dir: &Path, key_options: &[&str]) {
    let mut args = vec![
        "req",
        "-x509",
        "-nodes",
        "-days",
        "2",
        "-subj",
        "/CN=tpdf p12 test",
    ];
    args.extend_from_slice(key_options);
    args.extend_from_slice(&["-keyout", "key.pem", "-out", "cert.pem"]);
    openssl(dir, &args)
}

/// Exports `key.pem` and `cert.pem` in `dir` to `out` with `extra` options.
fn export(dir: &Path, out: &str, extra: &[&str]) -> Option<Vec<u8>> {
    let mut args = vec![
        "pkcs12",
        "-export",
        "-inkey",
        "key.pem",
        "-in",
        "cert.pem",
        "-passout",
        "pass:geheim",
        "-out",
        out,
    ];
    args.extend_from_slice(extra);
    if extra.contains(&"-legacy") {
        let output = Command::new("openssl")
            .args(&args)
            .current_dir(dir)
            .output()
            .expect("start openssl");
        let stderr = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
        if !output.status.success()
            && (stderr.contains("unable to load provider legacy")
                || stderr.contains("unknown option") && stderr.contains("legacy")
                || stderr.contains("unsupported") && stderr.contains("rc2"))
        {
            return None;
        }
        assert!(
            output.status.success(),
            "openssl pkcs12 {}: {stderr}",
            output.status
        );
    } else {
        openssl(dir, &args);
    }
    Some(std::fs::read(dir.join(out)).unwrap())
}

/// Whether `opened` signs a digest its own certificate's key verifies.
fn signs(opened: &Opened) -> bool {
    use ecdsa::signature::hazmat::PrehashVerifier as _;
    let digest = [0x42; 32];
    let signature = opened.sign(&digest).unwrap();
    let certificate = x509_cert::Certificate::from_der(&opened.certificate).unwrap();
    let public = certificate
        .tbs_certificate
        .subject_public_key_info
        .subject_public_key
        .as_bytes()
        .unwrap();
    match opened.kind() {
        KeyKind::P256 => {
            let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(public).unwrap();
            let sig = p256::ecdsa::Signature::from_der(&signature).unwrap();
            key.verify_prehash(&digest, &sig).is_ok()
        }
        KeyKind::P384 => {
            let key = p384::ecdsa::VerifyingKey::from_sec1_bytes(public).unwrap();
            let sig = p384::ecdsa::Signature::from_der(&signature).unwrap();
            key.verify_prehash(&digest, &sig).is_ok()
        }
        KeyKind::Rsa(_) => false,
    }
}

#[test]
fn ecdsa_files_open_and_sign_and_the_rest_are_refused_by_name() {
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    self_signed(
        dir,
        &["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"],
    );

    // Modern: OpenSSL 3's defaults.
    let modern = export(dir, "modern.p12", &[]).expect("a default export");
    let opened = open(&modern, "geheim").expect("modern P-256 opens");
    assert_eq!(opened.kind(), KeyKind::P256);
    assert!(
        opened.chain.is_empty(),
        "a file of one certificate has no chain"
    );
    assert!(
        signs(&opened),
        "the modern file's key signs for its certificate"
    );
    assert_eq!(open(&modern, "falsch").err(), Some(Refusal::WrongPassword));

    // The right password and a damaged MAC: only the MAC check can refuse
    // this, since everything it covers still decrypts.
    let mut pfx = pkcs12::pfx::Pfx::from_der(&modern).unwrap();
    let mac = pfx.mac_data.as_mut().expect("OpenSSL writes a MAC");
    let mut digest = mac.mac.digest.as_bytes().to_vec();
    digest[0] ^= 0x01;
    mac.mac.digest = der::asn1::OctetString::new(digest).unwrap();
    let tampered = pfx.to_der().unwrap();
    assert_eq!(
        open(&tampered, "geheim").err(),
        Some(Refusal::WrongPassword)
    );

    // Legacy: RC2-40 certificates, a triple-DES key, a SHA-1 MAC.
    match export(dir, "legacy.p12", &["-legacy"]) {
        Some(legacy) => {
            let opened = open(&legacy, "geheim").expect("legacy P-256 opens");
            assert!(signs(&opened), "the legacy file's key signs");
            assert_eq!(open(&legacy, "falsch").err(), Some(Refusal::WrongPassword));
        }
        None => println!("[SKIP] openssl has no legacy provider for RC2"),
    }

    // Certificates in the clear, the key under triple DES, a SHA-256 MAC.
    let mixed = export(
        dir,
        "mixed.p12",
        &[
            "-certpbe",
            "NONE",
            "-keypbe",
            "PBE-SHA1-3DES",
            "-macalg",
            "sha256",
        ],
    )
    .expect("a mixed export");
    assert!(signs(&open(&mixed, "geheim").expect("mixed opens")));

    // These exports reach different refusal paths: either the key or its
    // matching certificate is absent.
    for (name, excluded, input, pem) in [
        ("key-only.p12", "-nocerts", "-inkey", "key.pem"),
        ("cert-only.p12", "-nokeys", "-in", "cert.pem"),
    ] {
        openssl(
            dir,
            &[
                "pkcs12",
                "-export",
                excluded,
                input,
                pem,
                "-passout",
                "pass:geheim",
                "-out",
                name,
            ],
        );
        let bytes = std::fs::read(dir.join(name)).unwrap();
        assert_eq!(open(&bytes, "geheim").err(), Some(Refusal::NoKey), "{name}");
    }

    assert!(matches!(
        open(b"not a certificate file", "geheim"),
        Err(Refusal::Malformed(_))
    ));
}

#[test]
fn a_p384_key_signs_a_sha256_digest() {
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    self_signed(
        dir,
        &["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-384"],
    );
    let file = export(dir, "p384.p12", &[]).expect("a P-384 export");
    let opened = open(&file, "geheim").expect("P-384 opens");
    assert_eq!(opened.kind(), KeyKind::P384);
    assert!(signs(&opened));
}

#[test]
fn an_rsa_key_is_refused_and_says_what_can_sign_instead() {
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    self_signed(dir, &["-newkey", "rsa:2048"]);
    let file = export(dir, "rsa.p12", &[]).expect("an RSA export");
    let refused = open(&file, "geheim").err();
    assert_eq!(refused, Some(Refusal::Rsa));
    assert!(Refusal::Rsa.sentence().contains("smart card"));
}

#[test]
fn the_matching_leaf_is_selected_even_when_its_issuer_comes_first() {
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    openssl(
        dir,
        &[
            "req",
            "-x509",
            "-nodes",
            "-days",
            "2",
            "-subj",
            "/CN=tpdf p12 root",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-keyout",
            "ca.key",
            "-out",
            "ca.pem",
        ],
    );
    openssl(
        dir,
        &[
            "req",
            "-new",
            "-nodes",
            "-subj",
            "/CN=tpdf p12 leaf",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-keyout",
            "key.pem",
            "-out",
            "leaf.csr",
        ],
    );
    openssl(
        dir,
        &[
            "x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-days", "2",
            "-out", "cert.pem",
        ],
    );
    // OpenSSL always writes the certificate that matches the key first, so a
    // reader that took the first one would pass on its files by accident.
    // Certificates in the clear and no MAC, so the bags can be put in the
    // other order here: the root first.
    let file = export(
        dir,
        "chain.p12",
        &["-certfile", "ca.pem", "-certpbe", "NONE", "-nomac"],
    )
    .expect("an export with a chain");
    let file = root_first(&file);
    let opened = open(&file, "geheim").expect("opens");
    assert_eq!(opened.chain.len(), 1, "the root is the chain");
    let leaf = x509_cert::Certificate::from_der(&opened.certificate).unwrap();
    assert!(
        leaf.tbs_certificate.subject.to_string().contains("leaf"),
        "{}",
        leaf.tbs_certificate.subject
    );
    assert!(signs(&opened));
}

#[test]
fn compressed_points_sign_and_unrelated_certificates_stay_out_of_cms() {
    use cms::{content_info::ContentInfo, signed_data::SignedData};
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    let options = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"];
    self_signed(dir, &options);
    std::fs::rename(dir.join("cert.pem"), dir.join("unrelated.pem")).unwrap();
    self_signed(dir, &options);
    let original = open(&export(dir, "plain.p12", &[]).unwrap(), "geheim").unwrap();
    openssl(
        dir,
        &[
            "ec",
            "-in",
            "key.pem",
            "-conv_form",
            "compressed",
            "-out",
            "compressed.key",
        ],
    );
    openssl(
        dir,
        &[
            "req",
            "-x509",
            "-new",
            "-key",
            "compressed.key",
            "-days",
            "2",
            "-subj",
            "/CN=Compressed",
            "-out",
            "cert.pem",
        ],
    );
    let file = export(dir, "compressed.p12", &["-certfile", "unrelated.pem"]).unwrap();
    let opened = open(&file, "geheim").unwrap();
    let signer = x509_cert::Certificate::from_der(&opened.certificate).unwrap();
    assert_eq!(
        signer
            .tbs_certificate
            .subject_public_key_info
            .subject_public_key
            .raw_bytes()
            .len(),
        33
    );
    assert!(matches_key(&signer, &original.key));
    assert!(signs(&opened));
    assert!(opened.chain.is_empty());

    struct TestKey<'a>(&'a Opened);
    impl crate::sign_cms::Key for TestKey<'_> {
        fn sign_digest(&self, _: KeyKind, digest: &[u8; 32]) -> Result<Vec<u8>, String> {
            self.0.sign(digest)
        }
    }
    let signed = crate::sign_cms::build(
        &[7; 32],
        &opened.certificate,
        &opened.chain,
        &TestKey(&opened),
    )
    .unwrap();
    let content = ContentInfo::from_der(&signed).unwrap();
    let data = content.content.decode_as::<SignedData>().unwrap();
    let certs = data.certificates.unwrap();
    assert_eq!(
        certs
            .0
            .iter()
            .map(|cert| cert.to_der().unwrap())
            .collect::<Vec<_>>(),
        std::slice::from_ref(&opened.certificate)
    );

    // Rows written before issuer selection cached every extra certificate.
    openssl(
        dir,
        &[
            "x509",
            "-in",
            "unrelated.pem",
            "-outform",
            "DER",
            "-out",
            "unrelated.der",
        ],
    );
    let unrelated = std::fs::read(dir.join("unrelated.der")).unwrap();
    assert!(!matches_key(
        &x509_cert::Certificate::from_der(&unrelated).unwrap(),
        &opened.key
    ));
    let hex = |bytes: &[u8]| crate::encoding::hex_lower(bytes);
    let entry: crate::certfiles::Remembered = serde_json::from_value(serde_json::json!({
        "path": "test.p12", "certificate": hex(&opened.certificate), "chain": [hex(&unrelated)],
    }))
    .unwrap();
    assert!(entry.chain().is_empty());
}

#[test]
fn two_private_key_bags_require_a_separate_export() {
    use cms::content_info::ContentInfo;
    use der::asn1::OctetString;
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    let options = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"];
    self_signed(dir, &options);
    let first = export(dir, "one.p12", &["-nomac"]).unwrap();
    let mut pfx = pkcs12::pfx::Pfx::from_der(&first).unwrap();
    let contents = |pfx: &pkcs12::pfx::Pfx| {
        let raw = pfx.auth_safe.content.decode_as::<OctetString>().unwrap();
        Vec::<ContentInfo>::from_der(raw.as_bytes()).unwrap()
    };
    let mut safes = contents(&pfx);
    self_signed(dir, &options);
    let second = export(dir, "two.p12", &["-nomac"]).unwrap();
    safes.extend(contents(&pkcs12::pfx::Pfx::from_der(&second).unwrap()));
    let inner = OctetString::new(safes.to_der().unwrap()).unwrap();
    pfx.auth_safe.content = der::Any::encode_from(&inner).unwrap();
    assert_eq!(
        open(&pfx.to_der().unwrap(), "geheim").err(),
        Some(Refusal::MultipleKeys)
    );
}

#[test]
fn an_added_file_is_listed_reopened_and_refused_once_replaced() {
    let Some(workspace) = workspace() else { return };
    let dir = workspace.path();
    self_signed(
        dir,
        &["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"],
    );
    export(dir, "mine.p12", &[]).expect("an export");
    let file = dir.join("mine.p12");
    let store = dir.join("config").join("certificate-files.json");

    assert!(
        crate::certfiles::add(&store, &file, "falsch").is_err(),
        "a wrong password adds nothing"
    );
    assert!(crate::certfiles::read(&store).is_empty());

    let added = crate::certfiles::add(&store, &file, "geheim").expect("added");
    let listed = crate::certfiles::read(&store);
    assert_eq!(
        listed,
        std::slice::from_ref(&added),
        "the list holds the one file"
    );
    let again = crate::certfiles::add(&store, &file, "geheim").expect("added twice");
    assert_eq!(
        crate::certfiles::read(&store),
        [again],
        "adding again replaces, not duplicates"
    );
    let opened = crate::certfiles::reopen(&added, "geheim").expect("reopens");
    assert!(signs(&opened));
    let stored = std::fs::read_to_string(&store).unwrap();
    assert!(!stored.contains("geheim"), "the password is not written");

    // CLI and GUI imports take independent opens of the same store lock.
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for name in ["first.p12", "second.p12"] {
            let copy = dir.join(name);
            std::fs::copy(&file, &copy).unwrap();
            let (store, barrier) = (&store, &barrier);
            scope.spawn(move || {
                barrier.wait();
                crate::certfiles::add(store, &copy, "geheim").expect("concurrent import");
            });
        }
    });
    let entries = crate::certfiles::read(&store);
    for name in ["mine.p12", "first.p12", "second.p12"] {
        assert!(
            entries.iter().any(|entry| entry.path.ends_with(name)),
            "{name}"
        );
    }

    // Another certificate and key under the same name.
    self_signed(
        dir,
        &["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256"],
    );
    export(dir, "mine.p12", &[]).expect("a second export");
    let refused = crate::certfiles::reopen(&added, "geheim")
        .err()
        .unwrap_or_default();
    assert!(refused.contains("different certificate"), "{refused}");
}

/// `file` with the certificate bags of its unencrypted contents reversed.
fn root_first(file: &[u8]) -> Vec<u8> {
    use cms::content_info::ContentInfo;
    use der::asn1::OctetString;
    use der::Any;
    let data_of = |info: &ContentInfo| info.content.decode_as::<OctetString>();

    let mut pfx = pkcs12::pfx::Pfx::from_der(file).unwrap();
    let mut safes =
        Vec::<ContentInfo>::from_der(data_of(&pfx.auth_safe).unwrap().as_bytes()).unwrap();
    let mut reversed = 0;
    for safe in &mut safes {
        if safe.content_type.to_string() != ID_DATA {
            continue;
        }
        let mut bags =
            pkcs12::safe_bag::SafeContents::from_der(data_of(safe).unwrap().as_bytes()).unwrap();
        if bags
            .iter()
            .filter(|b| b.bag_id == pkcs12::PKCS_12_CERT_BAG_OID)
            .count()
            < 2
        {
            continue;
        }
        // `pkcs12` decodes a bag value with its [0] tag on and encodes it as
        // if it had none (`bag_value` in `pkcs12.rs`), so take the tag off.
        for bag in &mut bags {
            bag.bag_value = AnyRef::from_der(&bag.bag_value).unwrap().value().to_vec();
        }
        bags.reverse();
        let inner = OctetString::new(bags.to_der().unwrap()).unwrap();
        safe.content = Any::encode_from(&inner).unwrap();
        reversed += 1;
    }
    assert_eq!(
        reversed, 1,
        "one unencrypted list of certificates to reverse"
    );
    let outer = OctetString::new(safes.to_der().unwrap()).unwrap();
    pfx.auth_safe.content = Any::encode_from(&outer).unwrap();
    pfx.to_der().unwrap()
}
