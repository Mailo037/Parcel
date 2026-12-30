package app.parcel.mail

/** The Rust half of Parcel, see `native/src/android.rs`. */
object Native {
  init {
    System.loadLibrary("parcel_app")
  }

  /** Says where the data lies and which key opens the vault. [fresh] means that an older vault is lost. */
  external fun unlock(folder: String, key: String, fresh: Boolean)

  /** Fetches new mail and sends planned mail. Blocks until that is done. Empty when it could not even start. */
  external fun catchUp(): String
}
