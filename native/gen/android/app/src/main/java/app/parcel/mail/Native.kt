package app.parcel.mail

/** The Rust half of Parcel, see `native/src/android.rs`. */
object Native {
  init {
    System.loadLibrary("parcel_app")
  }

  /** Says where the data lies and which key opens the vault. */
  external fun unlock(folder: String, key: String)

  /**
   * Fetches new mail, sends planned mail and brings snoozed mail back. Blocks until that is done. Empty when it could
   * not even start.
   */
  external fun catchUp(): String
}
