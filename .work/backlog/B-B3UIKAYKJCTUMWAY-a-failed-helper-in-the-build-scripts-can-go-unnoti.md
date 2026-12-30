---
created: 2026-12-29
---

# B-B3UIKAYKJCTUMWAY A failed helper in the build scripts can go unnoticed in three places

## Why
Found by astra beside 6ba9973cd, where a lost list of objects made a sanitizer build fail to link. The same loss of a command's status is left in places where a build could go on with a wrong input. Each needs a helper to fail without a cause of its own, and for the first two in the same way twice, so none has been seen:
- scripts/objects.sh, `recipe=`: the list of headers is a substitution among `printf`'s arguments, so a failed `find` gives a shorter list under a valid key, and an object made with the same short list would be kept past a header that shadows another.
- scripts/vendor.sh, `description=`, and the pins scripts/build.sh hands it: a failed `portable`, `cksum` or `dep_identity` leaves its part of the key empty.
- scripts/build.sh, the check of the glibc floor: a failed `find` leaves programs out of it.

## Done-when
- In each of the three, a helper made to fail stops the build.
- The keys of the third-party store don't change, or the rebuild they cost is said.

## Notes
TODO
