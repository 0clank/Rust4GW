CREATE TABLE "collection" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"name" text NOT NULL,
	"note" text NOT NULL,
	"is_hidden" boolean DEFAULT false NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	"changed_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE TABLE "collection_report" (
	"collection_id" text NOT NULL,
	"user_id" text NOT NULL,
	"why" text NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "collection_report_collection_id_user_id_pk" PRIMARY KEY("collection_id","user_id")
);
--> statement-breakpoint
CREATE TABLE "collection_saved" (
	"collection_id" text NOT NULL,
	"user_id" text NOT NULL,
	CONSTRAINT "collection_saved_collection_id_user_id_pk" PRIMARY KEY("collection_id","user_id")
);
--> statement-breakpoint
CREATE TABLE "collection_team" (
	"id" text PRIMARY KEY NOT NULL,
	"collection_id" text NOT NULL,
	"shared_id" text,
	"tested_id" text,
	"content" jsonb,
	"place" integer NOT NULL,
	"note" text NOT NULL
);
--> statement-breakpoint
ALTER TABLE "collection" ADD CONSTRAINT "collection_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "collection_report" ADD CONSTRAINT "collection_report_collection_id_collection_id_fk" FOREIGN KEY ("collection_id") REFERENCES "public"."collection"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "collection_report" ADD CONSTRAINT "collection_report_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "collection_saved" ADD CONSTRAINT "collection_saved_collection_id_collection_id_fk" FOREIGN KEY ("collection_id") REFERENCES "public"."collection"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "collection_saved" ADD CONSTRAINT "collection_saved_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "collection_team" ADD CONSTRAINT "collection_team_collection_id_collection_id_fk" FOREIGN KEY ("collection_id") REFERENCES "public"."collection"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "collection_team" ADD CONSTRAINT "collection_team_shared_id_shared_id_fk" FOREIGN KEY ("shared_id") REFERENCES "public"."shared"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "collection_of_user" ON "collection" USING btree ("user_id");--> statement-breakpoint
CREATE INDEX "collection_report_of_user" ON "collection_report" USING btree ("user_id");--> statement-breakpoint
CREATE INDEX "collection_saved_by" ON "collection_saved" USING btree ("user_id");--> statement-breakpoint
CREATE UNIQUE INDEX "collection_team_shared" ON "collection_team" USING btree ("collection_id","shared_id");--> statement-breakpoint
CREATE INDEX "collection_with_shared" ON "collection_team" USING btree ("shared_id");