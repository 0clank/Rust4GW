CREATE TABLE "counted" (
	"day" text NOT NULL,
	"what" text NOT NULL,
	"count" integer NOT NULL,
	CONSTRAINT "counted_day_what_pk" PRIMARY KEY("day","what")
);
--> statement-breakpoint
CREATE TABLE "run" (
	"place" text NOT NULL,
	"mode" text NOT NULL,
	"version" text NOT NULL,
	"team_id" text NOT NULL,
	"seed" integer NOT NULL,
	"is_cleared" boolean NOT NULL,
	"seconds" integer NOT NULL,
	"deaths" integer NOT NULL,
	"left_over" integer NOT NULL,
	"is_checked" boolean DEFAULT false NOT NULL,
	"sender" text,
	"at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "run_place_mode_version_team_id_seed_pk" PRIMARY KEY("place","mode","version","team_id","seed")
);
--> statement-breakpoint
CREATE TABLE "tested" (
	"id" text PRIMARY KEY NOT NULL,
	"content" jsonb NOT NULL,
	"is_helped" boolean NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
ALTER TABLE "shared" ADD COLUMN "team_id" text;--> statement-breakpoint
ALTER TABLE "run" ADD CONSTRAINT "run_team_id_tested_id_fk" FOREIGN KEY ("team_id") REFERENCES "public"."tested"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "run_of_team" ON "run" USING btree ("team_id");--> statement-breakpoint
CREATE INDEX "run_at" ON "run" USING btree ("at");--> statement-breakpoint
CREATE INDEX "shared_team" ON "shared" USING btree ("team_id");