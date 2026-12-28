CREATE TABLE "rating" (
	"shared_id" text NOT NULL,
	"user_id" text NOT NULL,
	"stars" smallint NOT NULL,
	CONSTRAINT "rating_shared_id_user_id_pk" PRIMARY KEY("shared_id","user_id")
);
--> statement-breakpoint
CREATE TABLE "report" (
	"shared_id" text NOT NULL,
	"user_id" text NOT NULL,
	"why" text NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	CONSTRAINT "report_shared_id_user_id_pk" PRIMARY KEY("shared_id","user_id")
);
--> statement-breakpoint
CREATE TABLE "shared" (
	"id" text PRIMARY KEY NOT NULL,
	"user_id" text NOT NULL,
	"kind" text NOT NULL,
	"name" text NOT NULL,
	"note" text NOT NULL,
	"content" jsonb NOT NULL,
	"map" integer NOT NULL,
	"mode" text NOT NULL,
	"classes" text[] NOT NULL,
	"copies" integer DEFAULT 0 NOT NULL,
	"is_hidden" boolean DEFAULT false NOT NULL,
	"created_at" timestamp with time zone DEFAULT now() NOT NULL,
	"changed_at" timestamp with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
ALTER TABLE "rating" ADD CONSTRAINT "rating_shared_id_shared_id_fk" FOREIGN KEY ("shared_id") REFERENCES "public"."shared"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "rating" ADD CONSTRAINT "rating_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "report" ADD CONSTRAINT "report_shared_id_shared_id_fk" FOREIGN KEY ("shared_id") REFERENCES "public"."shared"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "report" ADD CONSTRAINT "report_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
ALTER TABLE "shared" ADD CONSTRAINT "shared_user_id_user_id_fk" FOREIGN KEY ("user_id") REFERENCES "public"."user"("id") ON DELETE cascade ON UPDATE no action;--> statement-breakpoint
CREATE INDEX "rating_of_user" ON "rating" USING btree ("user_id");--> statement-breakpoint
CREATE INDEX "report_of_user" ON "report" USING btree ("user_id");--> statement-breakpoint
CREATE UNIQUE INDEX "shared_name" ON "shared" USING btree ("user_id","kind","map","name");