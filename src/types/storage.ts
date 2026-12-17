export interface StorageLocations {
  db_dir: string;
  covers_dir: string;
}

export interface UpdateStorageLocationsPayload {
  db_dir: string | null;
  covers_dir: string | null;
  move_existing: boolean;
}
