# Legacy baseline archive status

**Status: blocked — archive file is not present in this repository.**

The manifest at `legacy-baseline/SHA256SUMS.txt` records the expected SHA-256:

```text
8f7ea3ce3ba1b452df7f9944d6bab6e4c5052a54bc796e7941bf996d798444ef  MegaMagic-Offline-Vouchers.zip
```

The archive path `legacy-baseline/MegaMagic-Offline-Vouchers.zip` currently returns not found on the repository's main branch. Therefore:

- The checksum has **not** been independently verified.
- No archive has been extracted or inspected.
- The legacy source has not been modified or replaced.
- Milestone 0 cannot be marked complete until the exact original archive is uploaded and its checksum matches the manifest.

Do not create a replacement archive or change the expected checksum to make the check pass. Obtain the original file from the user-provided source or its original storage location.
