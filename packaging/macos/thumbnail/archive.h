// Minimal ABI declarations for the system libarchive. No extraction to disk.
#include <stdint.h>
#include <stddef.h>
typedef struct archive Archive;
typedef struct archive_entry Entry;
Archive *archive_read_new(void);
int archive_read_support_format_zip(Archive *);
int archive_read_open_filename(Archive *, const char *, size_t);
int archive_read_next_header(Archive *, Entry **);
const char *archive_entry_pathname(Entry *);
int64_t archive_entry_size(Entry *);
long archive_read_data(Archive *, void *, size_t);
int archive_read_free(Archive *);
