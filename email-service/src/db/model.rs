pub struct ProcessedEvent {
	pub id:String,
	pub event_id: String,
	pub event_type: String,
	pub processed_at: chrono::NaiveDateTime,
}